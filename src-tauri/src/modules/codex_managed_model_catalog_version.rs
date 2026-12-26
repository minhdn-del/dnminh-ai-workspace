//! Version stamp of the managed catalog (`cockpit-model-catalog.json`).
//!
//! The catalog is generated but stays in the user's profile, so after an update the client could keep reading old content.
//! A meta file next to it holds the generator version and a content hash; startup compares both to decide about a rebuild.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Version of the catalog generator. Raise it whenever the layout or a model ability changes.
///
/// 3: thresholds always 90% of the window, GPT-6 context corrected to 256K.
/// 4: GPT-6.1 Sol added.
/// 5: templates and slots of retired models removed.
/// 6: real context and efforts of Grok 4.7.
/// 7: official Ultrafast tier for GPT-6.1 Sol and GPT-6 Astra.
/// 8: Ultrafast text left to the official client.
/// 9: Ultra effort for GPT-6.1 Terra.
/// 10: three efforts for third-party DeepSeek models.
/// 11: efforts of new DeepSeek models detected automatically.
/// 12: managed catalogs keep the image input of the current gateway route.
/// 13: GPT-6.1 Terra added to the default list.
/// 14: Responses Lite follows the real provider route.
/// 15: GPT slots of third-party routes use the standard client tools.
/// 16: old default context and threshold of GPT-6.1 Sol refreshed.
/// 17: GPT-6.2 Sol and Astra added to the default list.
/// 18: default GPT models in the order of the official picker.
pub(crate) const MANAGED_MODEL_CATALOG_GENERATOR_VERSION: u32 = 18;

const META_FILE_NAME: &str = "cockpit-model-catalog.meta.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ManagedModelCatalogMeta {
    generator: u32,
    #[serde(rename = "appVersion")]
    app_version: String,
    #[serde(rename = "catalogHash")]
    catalog_hash: String,
    #[serde(rename = "writtenAt")]
    written_at_ms: i64,
}

pub(crate) fn managed_catalog_meta_path(catalog_path: &Path) -> PathBuf {
    catalog_path.with_file_name(META_FILE_NAME)
}

fn managed_catalog_hash(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Update the stamp after the catalog was written; a failure only affects the version check.
pub(crate) fn write_managed_catalog_meta(catalog_path: &Path) -> Result<(), String> {
    let content = fs::read_to_string(catalog_path).map_err(|e| {
        format!(
            "Không đọc được danh mục mô hình để ghi dấu phiên bản: path={}, error={}",
            catalog_path.display(),
            e
        )
    })?;
    let meta = ManagedModelCatalogMeta {
        generator: MANAGED_MODEL_CATALOG_GENERATOR_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        catalog_hash: managed_catalog_hash(&content),
        written_at_ms: chrono::Utc::now().timestamp_millis(),
    };
    let serialized = serde_json::to_string_pretty(&meta)
        .map_err(|e| format!("Không chuyển được dấu phiên bản danh mục mô hình sang JSON: {}", e))?;
    crate::modules::atomic_write::write_string_atomic(
        &managed_catalog_meta_path(catalog_path),
        &serialized,
    )
}

/// Remove the stamp together with the catalog.
pub(crate) fn remove_managed_catalog_meta(catalog_path: &Path) {
    let path = managed_catalog_meta_path(catalog_path);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

/// Whether the managed catalog is older than the current generator.
///
/// - No catalog file: false
/// - Stamp missing, hash different or generator older: true
pub(crate) fn managed_catalog_needs_rebuild(catalog_path: &Path) -> bool {
    if !catalog_path.exists() {
        return false;
    }
    let Ok(content) = fs::read_to_string(catalog_path) else {
        return false;
    };
    let Ok(serialized) = fs::read_to_string(managed_catalog_meta_path(catalog_path)) else {
        return true;
    };
    let Ok(meta) = serde_json::from_str::<ManagedModelCatalogMeta>(&serialized) else {
        return true;
    };
    meta.generator != MANAGED_MODEL_CATALOG_GENERATOR_VERSION
        || meta.catalog_hash != managed_catalog_hash(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        fs::write(path, content).expect("write");
    }

    #[test]
    fn missing_catalog_never_needs_rebuild() {
        let dir = std::env::temp_dir().join(format!("catalog-meta-a-{}", std::process::id()));
        let catalog = dir.join("cockpit-model-catalog.json");
        let _ = fs::remove_dir_all(&dir);
        assert!(!managed_catalog_needs_rebuild(&catalog));
    }

    #[test]
    fn catalog_without_meta_needs_rebuild_until_stamped() {
        let dir = std::env::temp_dir().join(format!("catalog-meta-b-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let catalog = dir.join("cockpit-model-catalog.json");
        write(&catalog, "{\"models\":[]}");
        assert!(managed_catalog_needs_rebuild(&catalog));
        write_managed_catalog_meta(&catalog).expect("write meta");
        assert!(!managed_catalog_needs_rebuild(&catalog));
        // Changed from outside: the hash no longer matches, so rebuild.
        write(&catalog, "{\"models\":[{\"slug\":\"grok-4.6\"}]}");
        assert!(managed_catalog_needs_rebuild(&catalog));
        let _ = fs::remove_dir_all(&dir);
    }

}
