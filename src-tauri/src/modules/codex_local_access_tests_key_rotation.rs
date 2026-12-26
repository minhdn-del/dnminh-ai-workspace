// Runs the public rotation commands against isolated storage only.
async fn assert_key_rotation(primary: bool) {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let _env = LocalAccessTestDataGuard::new("key-rotation");
    super::with_chatgpt_plan_test_runtime(|| async {
        let first = super::build_local_access_api_key(Some("First key"));
        let second = super::build_local_access_api_key(Some("Second key"));
        let mut collection = super::new_empty_local_access_collection().unwrap();
        // A disabled service rotates keys without starting a listener.
        collection.enabled = false;
        collection.gateway_mode = CodexLocalAccessGatewayMode::Native;
        collection.api_key = first.key.clone();
        collection.api_keys = vec![first.clone(), second.clone()];
        super::normalize_collection_api_keys(&mut collection);
        super::save_collection_to_disk(&collection).unwrap();
        let collection = super::load_collection_from_disk().unwrap().unwrap();
        {
            let mut runtime = super::gateway_runtime().lock().await;
            runtime.loaded = true;
            runtime.collection = Some(collection);
        }
        let result = if primary {
            super::rotate_local_access_api_key().await
        } else {
            super::rotate_local_access_named_api_key(first.id.clone()).await
        };
        result.expect("rotate key");
        let saved = super::load_collection_from_disk().unwrap().unwrap();
        let find = |id: &str| saved.api_keys.iter().find(|key| key.id == id).unwrap();
        assert_ne!(find(&first.id).key, first.key);
        assert_eq!(saved.api_key, find(&first.id).key);
        assert_eq!(find(&first.id).enabled, first.enabled);
        assert_eq!(find(&second.id).key, second.key);
    })
    .await;
}

#[tokio::test]
async fn named_key_rotation_changes_only_that_key() {
    assert_key_rotation(false).await;
}

#[tokio::test]
async fn primary_key_rotation_changes_only_that_key() {
    assert_key_rotation(true).await;
}
