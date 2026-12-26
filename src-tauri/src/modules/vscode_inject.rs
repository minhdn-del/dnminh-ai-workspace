//! Encrypted secret storage shared by VS Code based clients.
//!
//! The key is Local State `os_crypt.encrypted_key`, protected with DPAPI. The
//! payload is `v10` + AES-256-GCM.

use std::path::{Path, PathBuf};

use aes_gcm::aead::generic_array::GenericArray;
use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use base64::{engine::general_purpose, Engine as _};
use rusqlite::Connection;

use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};

const V10_PREFIX: &[u8] = b"v10";
const V11_PREFIX: &[u8] = b"v11";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SafeStorageReadMode {
    Default,
    AntigravityOnly,
}

fn resolve_vscode_data_root(user_data_dir: Option<&str>) -> Result<PathBuf, String> {
    crate::modules::vscode_paths::resolve_vscode_data_root(user_data_dir)
}

fn build_secret_storage_item_key(extension_id: &str, key: &str) -> String {
    format!(
        r#"secret://{{"extensionId":"{}","key":"{}"}}"#,
        extension_id, key
    )
}

fn get_local_state_path(data_root: &Path) -> Result<PathBuf, String> {
    let path = crate::modules::vscode_paths::vscode_local_state_path(data_root);
    if path.exists() {
        Ok(path)
    } else {
        let attempted = crate::modules::vscode_paths::vscode_data_root_candidates()
            .ok()
            .filter(|candidates| candidates.iter().any(|candidate| candidate == data_root))
            .map(|candidates| {
                candidates
                    .iter()
                    .map(|candidate| {
                        crate::modules::vscode_paths::vscode_local_state_path(candidate)
                            .display()
                            .to_string()
                    })
                    .collect::<Vec<String>>()
                    .join(", ")
            });
        if let Some(paths) = attempted {
            Err(format!("VS Code Local State not found. Tried: {}", paths))
        } else {
            Err(format!("VS Code Local State not found: {}", path.display()))
        }
    }
}

fn get_windows_encryption_key(data_root: Option<&Path>) -> Result<Vec<u8>, String> {
    let owned_root;
    let root = if let Some(path) = data_root {
        path
    } else {
        owned_root = crate::modules::vscode_paths::resolve_vscode_data_root_for_state_db()?;
        owned_root.as_path()
    };
    let path = get_local_state_path(root)?;
    let content =
        std::fs::read_to_string(&path).map_err(|e| format!("Failed to read Local State: {}", e))?;

    let json: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse Local State JSON: {}", e))?;

    let encrypted_key_b64 = json["os_crypt"]["encrypted_key"]
        .as_str()
        .ok_or("Cannot find os_crypt.encrypted_key in Local State")?;

    let encrypted_key_bytes = general_purpose::STANDARD
        .decode(encrypted_key_b64)
        .map_err(|e| format!("Base64 decode failed for encrypted_key: {}", e))?;

    if encrypted_key_bytes.len() < 6 {
        return Err("encrypted_key data too short".to_string());
    }

    let prefix = String::from_utf8_lossy(&encrypted_key_bytes[..5]);
    if prefix != "DPAPI" {
        return Err(format!(
            "encrypted_key prefix is not DPAPI, got: {}",
            prefix
        ));
    }

    let dpapi_blob = &encrypted_key_bytes[5..];
    let key = dpapi_decrypt(dpapi_blob)?;
    if key.len() != 32 {
        return Err(format!(
            "Decrypted AES key has unexpected length: {}",
            key.len()
        ));
    }
    Ok(key)
}

fn dpapi_decrypt(encrypted: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: encrypted.len() as u32,
            pbData: encrypted.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };

        CryptUnprotectData(&mut input, None, None, None, None, 0, &mut output)
            .map_err(|_| "DPAPI CryptUnprotectData call failed".to_string())?;

        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(HLOCAL(output.pbData as *mut _));
        Ok(result)
    }
}

fn decrypt_windows_gcm_v10(key: &[u8], encrypted: &[u8]) -> Result<Vec<u8>, String> {
    if encrypted.len() < 31 {
        return Err("Encrypted data too short".to_string());
    }
    if &encrypted[..3] != V10_PREFIX {
        return Err(format!(
            "Not Windows v10 format, prefix: {:?}",
            &encrypted[..3]
        ));
    }

    let nonce_bytes = &encrypted[3..15];
    let ciphertext = &encrypted[15..];

    let cipher = Aes256Gcm::new(GenericArray::from_slice(key));
    let nonce = Nonce::from_slice(nonce_bytes);

    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| format!("AES-GCM decryption failed: {}", e))
}

fn detect_prefix(encrypted: &[u8]) -> Option<&'static str> {
    if encrypted.starts_with(V10_PREFIX) {
        Some("v10")
    } else if encrypted.starts_with(V11_PREFIX) {
        Some("v11")
    } else {
        None
    }
}


fn decrypt_secret_payload_with_mode_and_cooldown(
    encrypted: &[u8],
    data_root: Option<&Path>,
    mode: SafeStorageReadMode,
    passive_cooldown: bool,
) -> Result<Vec<u8>, String> {
    let _ = passive_cooldown;

    let _ = mode;
    let key = get_windows_encryption_key(data_root)?;
    return decrypt_windows_gcm_v10(&key, encrypted);

}

fn decode_buffer_data(buffer: &serde_json::Value) -> Result<Vec<u8>, String> {
    let data_arr = buffer["data"]
        .as_array()
        .ok_or("Secret data is not in Buffer format")?;

    let mut encrypted_bytes: Vec<u8> = Vec::with_capacity(data_arr.len());
    for (idx, v) in data_arr.iter().enumerate() {
        let n = v
            .as_u64()
            .ok_or_else(|| format!("Secret data element at index {} is not an integer", idx))?;
        if n > 255 {
            return Err(format!(
                "Secret data element at index {} is out of range ({} > 255)",
                idx, n
            ));
        }
        encrypted_bytes.push(n as u8);
    }

    Ok(encrypted_bytes)
}

fn try_decode_json_byte_array(arr: &[serde_json::Value]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(arr.len());
    for v in arr {
        let n = v.as_u64()?;
        if n > 255 {
            return None;
        }
        bytes.push(n as u8);
    }
    Some(bytes)
}

fn try_decode_prefixed_hex_ciphertext(text: &str) -> Option<Vec<u8>> {
    let trimmed = text.trim();
    let hex_str = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex_str.len() < 38 || hex_str.len() % 2 != 0 {
        return None;
    }
    if !hex_str.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(hex_str.len() / 2);
    for chunk in hex_str.as_bytes().chunks_exact(2) {
        let s = std::str::from_utf8(chunk).ok()?;
        out.push(u8::from_str_radix(s, 16).ok()?);
    }
    detect_prefix(&out).map(|_| out)
}

fn try_decode_prefixed_base64_ciphertext(text: &str) -> Option<Vec<u8>> {
    let trimmed = text.trim();
    if trimmed.len() < 24 {
        return None;
    }
    let bytes = general_purpose::STANDARD.decode(trimmed).ok()?;
    if bytes.len() < 19 {
        return None;
    }
    detect_prefix(&bytes).map(|_| bytes)
}

fn is_buffer_object_value(parsed: &serde_json::Value) -> bool {
    parsed.get("type").and_then(|value| value.as_str()) == Some("Buffer")
        || (parsed.get("type").is_none() && parsed.get("data").is_some_and(serde_json::Value::is_array))
}

fn decode_encrypted_bytes_to_utf8(
    encrypted_bytes: &[u8],
    data_root: Option<&Path>,
    mode: SafeStorageReadMode,
    passive_cooldown: bool,
) -> Result<String, String> {
    if detect_prefix(encrypted_bytes).is_none() {
        if let Ok(plain) = std::str::from_utf8(encrypted_bytes) {
            let trimmed = plain.trim();
            if (trimmed.starts_with('{') || trimmed.starts_with('['))
                && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
            {
                return Ok(plain.to_string());
            }
        }
    }
    let decrypted = decrypt_secret_payload_with_mode_and_cooldown(
        encrypted_bytes,
        data_root,
        mode,
        passive_cooldown,
    )?;
    String::from_utf8(decrypted).map_err(|e| format!("Decrypted data is not valid UTF-8: {}", e))
}

fn decode_secret_storage_value_with_mode(
    raw_value: &str,
    data_root: Option<&Path>,
    mode: SafeStorageReadMode,
) -> Result<String, String> {
    decode_secret_storage_value_with_mode_and_cooldown(raw_value, data_root, mode, false)
}

fn decode_secret_storage_value_with_mode_and_cooldown(
    raw_value: &str,
    data_root: Option<&Path>,
    mode: SafeStorageReadMode,
    passive_cooldown: bool,
) -> Result<String, String> {
    let parsed: serde_json::Value = match serde_json::from_str(raw_value) {
        Ok(value) => value,
        Err(_) => {
            if let Some(encrypted_bytes) = try_decode_prefixed_hex_ciphertext(raw_value)
                .or_else(|| try_decode_prefixed_base64_ciphertext(raw_value))
            {
                return decode_encrypted_bytes_to_utf8(
                    &encrypted_bytes,
                    data_root,
                    mode,
                    passive_cooldown,
                );
            }
            return Ok(raw_value.to_string());
        }
    };

    if is_buffer_object_value(&parsed) {
        let encrypted_bytes = decode_buffer_data(&parsed)?;
        return decode_encrypted_bytes_to_utf8(
            &encrypted_bytes,
            data_root,
            mode,
            passive_cooldown,
        );
    }

    if let Some(arr) = parsed.as_array() {
        if let Some(encrypted_bytes) =
            try_decode_json_byte_array(arr).filter(|bytes| detect_prefix(bytes).is_some())
        {
            return decode_encrypted_bytes_to_utf8(
                &encrypted_bytes,
                data_root,
                mode,
                passive_cooldown,
            );
        }
    }

    if let Some(value) = parsed.as_str() {
        let trimmed = value.trim();
        if trimmed.starts_with('{') {
            if let Ok(inner) = serde_json::from_str::<serde_json::Value>(trimmed) {
                if is_buffer_object_value(&inner) {
                    let encrypted_bytes = decode_buffer_data(&inner)?;
                    return decode_encrypted_bytes_to_utf8(
                        &encrypted_bytes,
                        data_root,
                        mode,
                        passive_cooldown,
                    );
                }
            }
        }
        if let Some(encrypted_bytes) = try_decode_prefixed_hex_ciphertext(trimmed)
            .or_else(|| try_decode_prefixed_base64_ciphertext(trimmed))
        {
            return decode_encrypted_bytes_to_utf8(
                &encrypted_bytes,
                data_root,
                mode,
                passive_cooldown,
            );
        }
        return Ok(value.to_string());
    }

    Ok(raw_value.to_string())
}

fn read_secret_storage_value_with_data_root_and_mode(
    data_root: &Path,
    extension_id: &str,
    key: &str,
    mode: SafeStorageReadMode,
) -> Result<Option<String>, String> {
    let db_path = data_root
        .join("User")
        .join("globalStorage")
        .join("state.vscdb");
    if !db_path.exists() {
        return Ok(None);
    }

    let conn = Connection::open(&db_path).map_err(|e| {
        format!(
            "Failed to open VS Code database {}: {}",
            db_path.display(),
            e
        )
    })?;
    let secret_key = build_secret_storage_item_key(extension_id, key);
    let raw_value: Option<String> = match conn.query_row(
        "SELECT value FROM ItemTable WHERE key = ?1",
        [secret_key.as_str()],
        |row| row.get(0),
    ) {
        Ok(value) => Some(value),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(err) => {
            return Err(format!(
                "Failed to query VS Code secret '{}' for extension '{}': {}",
                key, extension_id, err
            ))
        }
    };

    match raw_value {
        Some(value) => {
            decode_secret_storage_value_with_mode(&value, Some(data_root), mode).map(Some)
        }
        None => Ok(None),
    }
}

pub fn read_antigravity_secret_storage_value(
    extension_id: &str,
    key: &str,
    user_data_dir: Option<&str>,
) -> Result<Option<String>, String> {
    let data_root = resolve_vscode_data_root(user_data_dir)?;
    read_secret_storage_value_with_data_root_and_mode(
        &data_root,
        extension_id,
        key,
        SafeStorageReadMode::AntigravityOnly,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_secret_storage_value_handles_plaintext_json_with_data_and_unencrypted_buffer() {
        let plain_api_json = r#"{"code":0,"data":{"used":12,"total":100}}"#;
        assert_eq!(
            decode_secret_storage_value_with_mode(
                plain_api_json,
                None,
                SafeStorageReadMode::Default
            )
            .unwrap(),
            plain_api_json
        );

        let plain_inner = r#"{"token":"fixture-token","email":"user@example.com"}"#;
        let buffer_json = serde_json::json!({
            "type": "Buffer",
            "data": plain_inner.as_bytes()
        })
        .to_string();
        assert_eq!(
            decode_secret_storage_value_with_mode(
                &buffer_json,
                None,
                SafeStorageReadMode::Default
            )
            .unwrap(),
            plain_inner
        );

        assert!(try_decode_prefixed_hex_ciphertext("deadbeef").is_none());
        assert!(try_decode_prefixed_base64_ciphertext("eyJ0b2tlbiI6Inh5eiJ9").is_none());
    }
}
