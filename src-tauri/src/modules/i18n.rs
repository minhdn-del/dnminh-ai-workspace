use serde_json::Value;
use std::sync::LazyLock;

/// The interface languages, in the order the app prefers them.
pub(crate) const LOCALES: [&str; 2] = ["vi", "en"];

static VIETNAMESE: LazyLock<Value> =
    LazyLock::new(|| parse_catalog(include_str!("../../../src/locales/vi.json")));
static ENGLISH: LazyLock<Value> =
    LazyLock::new(|| parse_catalog(include_str!("../../../src/locales/en.json")));

fn parse_catalog(content: &str) -> Value {
    serde_json::from_str(content).expect("bundled language files must be valid JSON")
}

/// `en` for any English tag and `vi` for everything else, including the
/// languages that earlier versions offered.
pub(crate) fn resolve_locale(locale: &str) -> &'static str {
    let locale = locale.trim().replace('_', "-").to_lowercase();
    if locale == "en" || locale.starts_with("en-") {
        "en"
    } else {
        "vi"
    }
}

fn lookup_key<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    let mut current = value;
    for segment in key.split('.') {
        current = current.get(segment)?;
    }
    current.as_str()
}

pub fn translate(locale: &str, key: &str, replacements: &[(&str, &str)]) -> String {
    let catalog = if resolve_locale(locale) == "en" {
        &ENGLISH
    } else {
        &VIETNAMESE
    };
    let template = lookup_key(catalog, key)
        .or_else(|| lookup_key(&ENGLISH, key))
        .unwrap_or(key);

    let mut output = template.to_string();
    for (name, value) in replacements {
        output = output.replace(&format!("{{{{{}}}}}", name), value);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::translate;

    #[test]
    fn english_tags_use_english_and_everything_else_uses_vietnamese() {
        for locale in ["en", "en-us", "EN_GB"] {
            assert_eq!(translate(locale, "quotaAlert.modal.title", &[]), "Quota Alert");
        }
        for locale in ["vi", "vi-VN", "", "zh-cn", "ja"] {
            assert_eq!(
                translate(locale, "quotaAlert.modal.title", &[]),
                "Cảnh báo hạn mức"
            );
        }
    }

    #[test]
    fn unknown_keys_are_returned_unchanged() {
        assert_eq!(translate("vi", "missing.key", &[]), "missing.key");
    }

    #[test]
    fn interpolates_placeholders() {
        let text = translate(
            "en-us",
            "quotaAlert.bannerText",
            &[
                ("email", "demo@example.com"),
                ("threshold", "20"),
                ("lowest", "12"),
                ("models", "claude-sonnet-4"),
            ],
        );

        assert_eq!(
            text,
            "Quota alert for demo@example.com (threshold 20%, lowest 12%, models: claude-sonnet-4)"
        );
    }
}
