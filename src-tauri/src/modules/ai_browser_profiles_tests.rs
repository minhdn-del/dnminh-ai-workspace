use super::*;

fn create(store: &ProfileStore, name: &str) -> BrowserProfile {
    store.create(name, BrowserKind::Chrome, "#236b4e").unwrap()
}

#[test]
fn profile_registry_survives_restart_and_bookmarks_remain_account_bound() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(temp.path().join("ai-browser"));
    let first = create(&store, "Cá nhân");
    let second = store
        .create("Công việc", BrowserKind::Edge, "#AABBCC")
        .unwrap();
    let first = store
        .save_bookmark(&first.id, "Project", "https://chatgpt.com/g/project-one")
        .unwrap();
    let again = store
        .save_bookmark(
            &first.id,
            "Renamed project",
            "https://chatgpt.com/g/project-one",
        )
        .unwrap();
    assert_eq!(again.bookmarks.len(), 1);
    assert_eq!(again.bookmarks[0].id, first.bookmarks[0].id);
    store.mark_opened(&first.id).unwrap();
    let restarted = ProfileStore::new(temp.path().join("ai-browser"));
    let restored = restarted.get(&first.id).unwrap();
    assert_eq!(restored.name, "Cá nhân");
    assert_eq!(restored.bookmarks[0].title, "Renamed project");
    assert!(restored.last_opened_at.is_some());
    assert!(restarted.get(&second.id).unwrap().bookmarks.is_empty());
    let removed = restarted
        .remove_bookmark(&first.id, &restored.bookmarks[0].id)
        .unwrap();
    assert!(removed.bookmarks.is_empty());
    assert_eq!(restarted.get(&second.id).unwrap().color, "#aabbcc");
}

#[test]
fn archiving_keeps_the_owned_directory_and_does_not_change_browser_identity() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(temp.path().join("ai-browser"));
    let profile = create(&store, "Account");
    let directory = store.profile_directory(&profile).unwrap();
    fs::write(directory.join("synthetic-browser-state"), "keep").unwrap();
    let archived = store
        .update(&profile.id, "Archived account", "#ff0000", true)
        .unwrap();
    assert!(archived.archived);
    assert_eq!(archived.browser, profile.browser);
    assert_eq!(
        fs::read_to_string(directory.join("synthetic-browser-state")).unwrap(),
        "keep"
    );
    let restored = store
        .update(&profile.id, "Restored", "#ff0000", false)
        .unwrap();
    assert_eq!(store.profile_directory(&restored).unwrap(), directory);
}

#[test]
fn paths_use_canonical_ids_instead_of_user_names_and_never_overlap() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(temp.path().join("ai-browser"));
    let first = create(&store, "../name is only a label");
    let second = create(&store, "../name is only a label");
    let first_dir = store.profile_directory(&first).unwrap();
    let second_dir = store.profile_directory(&second).unwrap();
    assert_ne!(first_dir, second_dir);
    assert_eq!(
        first_dir,
        temp.path()
            .join("ai-browser/profiles")
            .join(&first.id)
            .join("chrome")
    );
    for id in [
        "../Default",
        "C:/Users/me",
        "../profiles",
        "",
        "{98d5be3e-a76b-4fb3-b6b9-229d0543cda5}",
    ] {
        let mut changed = first.clone();
        changed.id = id.into();
        assert!(store.profile_directory(&changed).is_err());
    }
}

#[test]
fn exact_chatgpt_https_links_are_normalized_and_unsafe_links_rejected() {
    assert_eq!(
        validate_url("  https://chatgpt.com  ").unwrap(),
        "https://chatgpt.com/"
    );
    assert!(validate_url("https://chatgpt.com/c/conversation?x=1#part").is_ok());
    assert!(validate_url("https://CHATGPT.COM/g/project").is_ok());
    for value in [
        "http://chatgpt.com/",
        "https://chatgpt.com.evil.test/",
        "https://evil.test/chatgpt.com",
        "https://user@chatgpt.com/",
        "https://:password@chatgpt.com/",
        "https://chatgpt.com:443/",
        "https://chatgpt.com:8443/",
        "https://chatgpt.com./",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "https://chatgpt.com\\@evil.test/",
        "https://chatgpt.com/\nfoo",
        "--remote-debugging-port=9222",
        "https://chatgpt.com/c/a b",
        "//chatgpt.com/",
    ] {
        assert!(validate_url(value).is_err(), "accepted {value:?}");
    }
    assert!(validate_url(&format!("https://chatgpt.com/{}", "a".repeat(4096))).is_err());
}

#[test]
fn validation_failure_does_not_replace_registry_and_corruption_is_not_silently_reset() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("ai-browser");
    let store = ProfileStore::new(root.clone());
    let profile = create(&store, "Keep");
    let path = root.join("profiles.json");
    let original = fs::read(&path).unwrap();
    assert!(store.update(&profile.id, "", "#236b4e", false).is_err());
    assert!(store
        .save_bookmark(&profile.id, "bad", "https://evil.test/")
        .is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::write(&path, b"broken registry").unwrap();
    assert!(store.create("New", BrowserKind::Edge, "#ffffff").is_err());
    assert_eq!(fs::read(&path).unwrap(), b"broken registry");
}

#[test]
fn concurrent_profile_and_bookmark_changes_are_persisted_without_lost_updates() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("ai-browser");
    let profile = create(&ProfileStore::new(root.clone()), "Shared");
    std::thread::scope(|scope| {
        for index in 0..8 {
            let root = root.clone();
            let id = profile.id.clone();
            scope.spawn(move || {
                let store = ProfileStore::new(root);
                store
                    .create(&format!("Profile {index}"), BrowserKind::Chrome, "#000000")
                    .unwrap();
                store
                    .save_bookmark(
                        &id,
                        &format!("Link {index}"),
                        &format!("https://chatgpt.com/c/{index}"),
                    )
                    .unwrap();
            });
        }
    });
    let restarted = ProfileStore::new(root);
    assert_eq!(restarted.list().unwrap().len(), 9);
    assert_eq!(restarted.get(&profile.id).unwrap().bookmarks.len(), 8);
}

#[test]
fn unsupported_registry_version_is_not_overwritten() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("profiles.json");
    fs::write(&path, r#"{"version":2,"profiles":[]}"#).unwrap();
    let store = ProfileStore::new(temp.path().to_path_buf());
    assert!(store
        .create("Keep future format", BrowserKind::Chrome, "#000000")
        .is_err());
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        r#"{"version":2,"profiles":[]}"#
    );
}

#[cfg(unix)]
#[test]
fn linked_profile_directories_and_registry_files_are_rejected() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("ai-browser");
    let outside = temp.path().join("personal-browser");
    fs::create_dir(&outside).unwrap();
    let store = ProfileStore::new(root.clone());
    let profile = create(&store, "Independent");
    fs::create_dir(root.join("profiles")).unwrap();
    symlink(&outside, root.join("profiles").join(&profile.id)).unwrap();
    assert!(store.profile_directory(&profile).is_err());
    assert!(store.embedded_directory(&profile.id).is_err());
    let protected = outside.join("do-not-touch");
    fs::write(&protected, "preserve").unwrap();
    fs::remove_file(root.join("profiles.json")).unwrap();
    symlink(&protected, root.join("profiles.json")).unwrap();
    assert!(store.list().is_err());
    assert_eq!(fs::read_to_string(protected).unwrap(), "preserve");
}

#[test]
fn embedded_storage_is_separate_stable_and_uses_only_canonical_identity() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProfileStore::new(temp.path().join("ai-browser"));
    let a = create(&store, "One");
    let b = create(&store, "Two");
    let external = store.profile_directory(&a).unwrap();
    let embedded = store.embedded_directory(&a.id).unwrap();
    assert_ne!(external, embedded);
    assert_ne!(embedded, store.embedded_directory(&b.id).unwrap());
    assert!(embedded.ends_with(std::path::Path::new(&a.id).join("webview2")));
    fs::write(embedded.join("fixture-state"), b"retained").unwrap();
    store.update(&a.id, "Renamed", "#aabbcc", true).unwrap();
    assert_eq!(embedded, store.embedded_directory(&a.id).unwrap());
    assert_eq!(
        fs::read(embedded.join("fixture-state")).unwrap(),
        b"retained"
    );
    for invalid in ["../other", "", "C:\\users", "{}"] {
        assert!(store.embedded_directory(invalid).is_err());
    }
}

#[test]
fn version_one_registry_without_light_session_migrates_non_destructively() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("ai-browser");
    let store = ProfileStore::new(root.clone());
    let profile = create(&store, "Existing");
    let registry = root.join("profiles.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&registry).unwrap()).unwrap();
    json["profiles"][0]
        .as_object_mut()
        .unwrap()
        .remove("light_session_enabled");
    fs::write(&registry, serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(!store.get(&profile.id).unwrap().light_session_enabled);
    store.set_light_session(&profile.id, true).unwrap();
    assert!(
        ProfileStore::new(root)
            .get(&profile.id)
            .unwrap()
            .light_session_enabled
    );
    assert_eq!(store.get(&profile.id).unwrap().id, profile.id);
    store.set_light_session(&profile.id, false).unwrap();
    assert!(!store.get(&profile.id).unwrap().light_session_enabled);
}
