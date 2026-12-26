// Default vision support per model.
//
// Without an explicit setting the full model id is looked up in the built-in Codex and provider catalogs. A vendor prefix
// such as `vendor/gpt-5.6-sol` is allowed; unknown models default to false. Explicit settings win.
// codexModelProviderVision.ts reads the same catalog.

/// Parses `gpt-<major>.<minor>`; returns None for anything else.
pub(crate) fn parse_gpt_model_version(model_id: &str) -> Option<(u32, u32)> {
    let normalized = model_id.trim().to_ascii_lowercase();
    // Use the last part of `openai/gpt-5.6-sol`, so a vendor prefix does not matter.
    let name = normalized.rsplit('/').next().unwrap_or(normalized.as_str());
    let rest = name.strip_prefix("gpt-")?;
    let head = rest.split(|c: char| !c.is_ascii_digit() && c != '.').next()?;
    let mut parts = head.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts
        .next()
        .and_then(|item| item.parse::<u32>().ok())
        .unwrap_or(0);
    Some((major, minor))
}

/// Default vision support from the full model id and input types in models.json.
pub(crate) fn model_defaults_to_vision_input(model_id: &str) -> bool {
    let normalized = model_id.trim().to_ascii_lowercase();
    let name = normalized.rsplit('/').next().unwrap_or(normalized.as_str());
    if let Some(supports_vision) = crate::modules::codex_model_catalog::bundled_model_supports_vision(name) {
        return supports_vision;
    }
    static CATALOG: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    let catalog = CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../resources/codex/models.json"
        )))
        .expect("Embedded models.json should be valid")
    });
    catalog
        .as_object()
        .expect("Embedded models.json should contain provider model lists")
        .values()
        .filter_map(serde_json::Value::as_array)
        .flatten()
        .any(|model| {
            model.get("id").and_then(serde_json::Value::as_str)
                .is_some_and(|id| id.trim().eq_ignore_ascii_case(name))
                && model.get("supportedInputModalities").and_then(serde_json::Value::as_array)
                    .is_some_and(|modalities| modalities.iter().any(|modality| modality.as_str() == Some("image")))
        })
}
