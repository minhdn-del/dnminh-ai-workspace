// Restore durable history first, then append official-compatible index entries.
fn restore_trashed_session_entry(
    entry: &TrashedSessionEntry,
) -> Result<RestoreTrashedSessionOutcome, String> {
    restore_trashed_session_entry_with_metadata_rebuild(entry, true)
}

fn restore_trashed_session_entry_with_metadata_rebuild(
    entry: &TrashedSessionEntry,
    rebuild_metadata: bool,
) -> Result<RestoreTrashedSessionOutcome, String> {
    if !entry.trashed_rollout_path.exists() {
        return Err(format!(
            "Tệp phiên trong thùng rác không tồn tại nên không khôi phục được ({}): {}",
            entry.manifest.session_id,
            entry.trashed_rollout_path.display()
        ));
    }

    let session_id = entry.manifest.session_id.clone();
    if let Some(trashed_session_id) = rollout_session_id(&entry.trashed_rollout_path)? {
        if trashed_session_id != session_id {
            return Err(format!(
                "Tệp phiên trong thùng rác không khớp danh sách nên không khôi phục được (danh sách: {}, tệp: {}): {}",
                session_id,
                trashed_session_id,
                entry.trashed_rollout_path.display()
            ));
        }
    }

    let target_rollout_path = entry.manifest.original_rollout_path.clone();
    let published = restore_publish::copy_if_absent(
        &entry.trashed_rollout_path,
        &target_rollout_path,
        |staged| {
            if rollout_session_id(staged)?.as_deref() != Some(session_id.as_str()) {
                return Err(format!(
                    "Tệp phiên trong thùng rác không khớp danh sách nên không khôi phục được ({}): {}",
                    session_id,
                    entry.trashed_rollout_path.display()
                ));
            }
            Ok(())
        },
    )
    .map_err(|error| {
        format!(
            "Không khôi phục được tệp phiên ({} -> {}): {}",
            entry.trashed_rollout_path.display(),
            target_rollout_path.display(),
            error
        )
    })?;

    if !published {
        match rollout_session_id(&target_rollout_path)? {
            Some(existing_session_id) if existing_session_id == session_id => {}
            Some(existing_session_id) => {
                return Err(format!(
                    "Chỗ đích đã có tệp phiên khác nên không khôi phục để tránh ghi đè (cần khôi phục: {}, đang có: {}): {}",
                    session_id,
                    existing_session_id,
                    target_rollout_path.display()
                ));
            }
            None => {
                return Err(format!(
                    "Chỗ đích đã có tệp không rõ mã phiên nên không khôi phục để tránh ghi đè ({}): {}",
                    session_id,
                    target_rollout_path.display()
                ));
            }
        }
    }

    let session_index_entry = build_restored_session_index_entry(entry, &target_rollout_path);
    upsert_session_index_with_entry(
        &entry.manifest.instance_root,
        &session_id,
        &session_index_entry,
    )
    .map_err(|error| {
        modules::i18n::translate(
            &modules::config::get_user_config().language,
            "codex.sessionManager.messages.restoreIndexRetry",
            &[("error", &error)],
        )
    })?;
    // Publication is intentionally monotonic. An index failure leaves both the
    // durable target and the trash original available for an idempotent retry.

    let mut metadata_rebuild_failed = false;
    if rebuild_metadata {
        if let Err(error) = modules::codex_official_app_server::rebuild_thread_metadata(
            &entry.manifest.instance_root,
        ) {
            metadata_rebuild_failed = true;
            modules::logger::log_warn(&format!(
                "Đã khôi phục phiên nhưng Codex chính thức không dựng lại được danh sách phiên ({}): {}",
                entry.manifest.instance_name, error
            ));
        }
    }

    if let Err(error) = fs::remove_dir_all(&entry.entry_dir) {
        modules::logger::log_warn(&format!(
            "Đã khôi phục phiên nhưng không dọn được mục trong thùng rác ({}): {}",
            entry.entry_dir.display(),
            error
        ));
    } else {
        cleanup_empty_trash_ancestors(&entry.entry_dir);
    }

    Ok(RestoreTrashedSessionOutcome {
        metadata_rebuild_failed,
    })
}
