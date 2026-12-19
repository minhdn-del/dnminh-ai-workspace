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
