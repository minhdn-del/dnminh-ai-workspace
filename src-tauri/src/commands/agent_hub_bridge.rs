use serde_json::Value;
#[tauri::command]
pub async fn agent_hub(
    window: tauri::WebviewWindow,
    req: Value,
    events: tauri::ipc::Channel<Value>,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("Chỉ cửa sổ chính được mở phiên.".into());
    }
    if req["action"] == "attachmentPreview" {
        return super::agent_hub::attachments::preview(&window, &req).await;
    }
    if req["action"] == "notify" {
        // A turn ended or the AI needs an answer while the person is looking elsewhere.
        use tauri::Manager;
        use tauri_plugin_notification::NotificationExt;
        if window.is_focused().unwrap_or(false) {
            return Ok(Value::Bool(false));
        }
        let short = |key: &str, max: usize| req[key].as_str().unwrap_or_default().trim().chars().take(max).collect::<String>();
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
        window.app_handle().notification().builder().title(short("title", 80)).body(short("body", 240)).show().map_err(|e| e.to_string())?;
        return Ok(Value::Bool(true));
    }
    if req["action"] == "export" {
        // The person picks where the file goes in the system's own dialog; the window never names a path.
        use tauri::Manager;
        use tauri_plugin_dialog::DialogExt;
        let text = req["text"].as_str().unwrap_or_default().to_owned();
        if text.is_empty() || text.len() > 16_000_000 {
            return Err("Không có nội dung để lưu.".into());
        }
        let name = file_name(req["name"].as_str().unwrap_or_default());
        let app = window.app_handle().clone();
        return tauri::async_runtime::spawn_blocking(move || {
            let Some(picked) = app.dialog().file().set_file_name(name).add_filter("Markdown", &["md"]).blocking_save_file() else {
                return Ok(Value::String(String::new()));
            };
            let path = picked.into_path().map_err(|e| e.to_string())?;
            std::fs::write(&path, text).map_err(|e| format!("Không ghi được tệp: {e}"))?;
            Ok(Value::String(path.to_string_lossy().into_owned()))
        }).await.map_err(|_| "Không lưu được tệp.".to_string())?;
    }
    if req["action"]=="desktopAccounts" {
        return tauri::async_runtime::spawn_blocking(||{
            let index=crate::modules::codex_account::load_account_index();
            let rows=index.accounts.iter().map(|a|serde_json::json!({"email":a.email,"current":Some(&a.id)==index.current_account_id.as_ref(),"plan":a.plan_type})).collect::<Vec<_>>();
            let claude=crate::modules::claude_account::workspace_display_accounts();
            let mut servers=Vec::new();
            let mut extensions=Vec::new();
            if let Ok(p)=crate::modules::claude_account::get_default_claude_desktop_user_data_dir(){
                if let Ok(bytes)=std::fs::read(p.join("claude_desktop_config.json")){
                    if let Ok(v)=serde_json::from_slice::<Value>(&bytes){
                        if let Some(items)=v["mcpServers"].as_object(){servers.extend(items.keys().cloned());}
                    }
                }
                if let Ok(entries)=std::fs::read_dir(p.join("Claude Extensions")){
                    for item in entries.flatten().take(300){
                        if item.path().is_dir(){extensions.push(item.file_name().to_string_lossy().into_owned());}
                    }
                }
            }
            serde_json::json!({"codex":rows,"claude":claude,"servers":servers,"extensions":extensions})
        }).await.map_err(|_|"Không đọc được danh sách ứng dụng.".to_string());
    }
    let emit = move |v| events.send(v).map_err(|e| e.to_string());
    super::agent_hub::dispatch(req, &emit).await
}

/// A file name made from a session's title: nothing a file system refuses, never empty.
fn file_name(title: &str) -> String {
    let clean = title.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect::<String>();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect::<String>();
    let clean = clean.trim_matches(['.', ' ']);
    format!("{}.md", if clean.is_empty() { "hoi-thoai" } else { clean })
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn an_exported_conversation_gets_a_name_every_file_system_accepts() {
        assert_eq!(file_name("Sửa lỗi trong src/pages/Orders.tsx"), "Sửa lỗi trong src pages Orders.tsx.md");
        assert_eq!(file_name("a:b*c?\"d\"<e>|f\\g\n"), "a b c d e f g.md");
        assert_eq!(file_name("  ...  "), "hoi-thoai.md");
        assert_eq!(file_name(""), "hoi-thoai.md");
        assert_eq!(file_name(&"x".repeat(200)).chars().count(), 83);
    }
}
