use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};

const MAX_IMAGE: usize = 8 * 1024 * 1024;
const MAX_BATCH: usize = 16 * 1024 * 1024;

fn mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") { Some("image/png") }
    else if bytes.starts_with(b"\xff\xd8\xff") { Some("image/jpeg") }
    else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") { Some("image/gif") }
    else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") { Some("image/webp") }
    else { None }
}

// Only the main window can request a preview. The dialog/drop plugin must
// already have granted access to this exact local file.
pub(in crate::commands) async fn preview(window: &tauri::WebviewWindow, req: &Value) -> Answer {
    use tauri_plugin_fs::FsExt;
    let path = PathBuf::from(field(req, "path"));
    let denied = "Không xem trước được ảnh đã chọn.";
    let scope = window.try_fs_scope().ok_or(denied)?;
    if !path.is_absolute() || !scope.is_allowed(&path) ||
        !matches!(path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),
            "png"|"jpg"|"jpeg"|"webp"|"gif") { return Err(denied.into()); }
    picture(&path, denied).await
}
/// A picture file as something the window can show. What it is comes from its bytes, never its name.
pub(super) async fn picture(path: &Path, denied: &str) -> Answer {
    let meta = tokio::fs::symlink_metadata(path).await.map_err(|_| denied)?;
    if !meta.is_file() || meta.len() > MAX_IMAGE as u64 { return Err(denied.into()); }
    let mut bytes = Vec::new();
    use tokio::io::AsyncReadExt;
    tokio::fs::File::open(path).await.map_err(|_| denied)?.take(MAX_IMAGE as u64 + 1)
        .read_to_end(&mut bytes).await.map_err(|_| denied)?;
    if bytes.len() > MAX_IMAGE { return Err(denied.into()); }
    let mime = mime(&bytes).ok_or(denied)?;
    Ok(Value::String(format!("data:{mime};base64,{}", STANDARD.encode(&bytes))))
}

// Clipboard images stay in the current message. They never need a global
// clipboard permission, a shared temporary directory or a path in the prompt.
pub(super) fn pasted(req: &Value, claude: bool) -> Result<Vec<Value>, String> {
    let mut result = Vec::new();
    let Some(images) = req.get("pasted") else { return Ok(result) };
    let invalid = "Ảnh dán không hợp lệ hoặc quá lớn.";
    let items = images.as_array().ok_or(invalid)?;
    if items.len() + req["images"].as_array().map_or(0, Vec::len) > 6 {
        return Err("Mỗi lượt tối đa 6 tệp.".into());
    }
    let mut total = 0;
    for item in items {
        let url = item.as_str().ok_or(invalid)?;
        if url.len() > MAX_IMAGE.div_ceil(3) * 4 + 64 { return Err(invalid.into()); }
        let (prefix, data) = url.split_once(',').ok_or(invalid)?;
        let bytes = STANDARD.decode(data).map_err(|_| invalid)?;
        let kind = mime(&bytes).ok_or(invalid)?;
        total += bytes.len();
        if bytes.len() > MAX_IMAGE || total > MAX_BATCH || prefix != format!("data:{kind};base64") {
            return Err(invalid.into());
        }
        result.push(if claude {
            json!({"type":"image","source":{"type":"base64","media_type":kind,"data":data}})
        } else {
            json!({"type":"image","url":url})
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_is_a_content_block_for_each_provider() {
        let url = "data:image/png;base64,iVBORw0KGgo=";
        let req = json!({"pasted":[url]});
        assert_eq!(pasted(&req,false).unwrap()[0], json!({"type":"image","url":url}));
        assert_eq!(pasted(&req,true).unwrap()[0]["source"]["media_type"],"image/png");
        assert!(pasted(&json!({}),false).unwrap().is_empty());
    }
    #[test]
    fn refuses_remote_images_wrong_media_and_too_many_files() {
        for input in ["https://example.invalid/a", "data:image/png;base64,SGVsbG8=",
            "data:image/webp;base64,iVBORw0KGgo=", "data:image/svg+xml;base64,PHN2Zz4="] {
            assert!(pasted(&json!({"pasted":[input]}),false).is_err());
        }
        assert!(pasted(&json!({"pasted":["data:image/png;base64,iVBORw0KGgo="],"images":[1,2,3,4,5,6]}),false).is_err());
    }
}
