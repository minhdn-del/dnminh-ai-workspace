use crate::modules::remote_config::{self, RemoteConfigState};

#[tauri::command]
pub fn remote_config_get_state() -> RemoteConfigState {
    remote_config::get_local_config_state()
}
