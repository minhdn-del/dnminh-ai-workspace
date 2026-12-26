//! Reads quota fields out of the raw provider responses stored with each account.

use crate::models::codebuddy::CodebuddyAccount;
use crate::models::workbuddy::WorkbuddyAccount;
use serde_json::Value;

pub(super) fn pick_preferred_trae_pack<'a>(usage_raw: Option<&'a Value>) -> Option<&'a Value> {
    let packs = get_nested_value(usage_raw?, &["user_entitlement_pack_list"])?.as_array()?;
    let priority = [6.0_f64, 4.0, 1.0, 9.0, 8.0, 0.0];

    for product_type in priority {
        for pack in packs {
            let current_type = pick_first_number(
                pack,
                &[
                    &["entitlement_base_info", "product_type"],
                    &["product_type"],
                ],
            );
            if current_type == Some(3.0) {
                continue;
            }
            if current_type == Some(product_type) {
                return Some(pack);
            }
        }
    }

    packs.first()
}

pub(super) fn pick_trae_pack_reset(pack: &Value) -> Option<String> {
    let raw = pick_first_number(pack, &[&["entitlement_base_info", "end_time"]])?;
    if raw <= 0.0 {
        return None;
    }
    let ts = (raw as i64).saturating_add(1);
    let text = format_unix_timestamp(Some(ts));
    if text == "-" {
        None
    } else {
        Some(text)
    }
}

pub(super) fn get_copilot_snapshot<'a>(snapshots: &'a Value, key: &str) -> Option<&'a Value> {
    if matches!(key, "premium_models" | "premium_interactions") {
        return get_nested_value(snapshots, &["premium_models"])
            .or_else(|| get_nested_value(snapshots, &["premium_interactions"]));
    }
    get_nested_value(snapshots, &[key])
}

pub(super) fn extract_codebuddy_resources(account: &CodebuddyAccount) -> Vec<&serde_json::Map<String, Value>> {
    let mut out = Vec::new();

    if let Some(quota_raw) = account.quota_raw.as_ref() {
        if let Some(list) = get_nested_value(
            quota_raw,
            &["userResource", "data", "Response", "Data", "Accounts"],
        )
        .and_then(Value::as_array)
        {
            for item in list {
                if let Some(obj) = item.as_object() {
                    out.push(obj);
                }
            }
        }
    }

    if out.is_empty() {
        if let Some(usage_raw) = account.usage_raw.as_ref() {
            if let Some(list) =
                get_nested_value(usage_raw, &["data", "Response", "Data", "Accounts"])
                    .and_then(Value::as_array)
            {
                for item in list {
                    if let Some(obj) = item.as_object() {
                        out.push(obj);
                    }
                }
            }
        }
    }

    out
}

pub(super) fn extract_workbuddy_resources(account: &WorkbuddyAccount) -> Vec<&serde_json::Map<String, Value>> {
    let mut out = Vec::new();

    if let Some(quota_raw) = account.quota_raw.as_ref() {
        if let Some(list) = get_nested_value(
            quota_raw,
            &["userResource", "data", "Response", "Data", "Accounts"],
        )
        .and_then(Value::as_array)
        {
            for item in list {
                if let Some(obj) = item.as_object() {
                    out.push(obj);
                }
            }
        }
    }

    if out.is_empty() {
        if let Some(usage_raw) = account.usage_raw.as_ref() {
            if let Some(list) =
                get_nested_value(usage_raw, &["data", "Response", "Data", "Accounts"])
                    .and_then(Value::as_array)
            {
                for item in list {
                    if let Some(obj) = item.as_object() {
                        out.push(obj);
                    }
                }
            }
        }
    }

    out
}

pub(super) fn pick_number_in_item(item: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<f64> {
    for key in keys {
        if let Some(value) = item.get(*key).and_then(as_f64) {
            return Some(value);
        }
    }
    None
}

pub(super) fn pick_string_in_item(item: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(value) = item.get(*key).and_then(Value::as_str) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub(super) fn compute_cursor_used_percent_from_amount(raw_usage: &Value) -> Option<f64> {
    let used = pick_first_number(
        raw_usage,
        &[
            &["individualUsage", "plan", "used"],
            &["individual_usage", "plan", "used"],
            &["planUsage", "used"],
            &["plan_usage", "used"],
            &["individualUsage", "plan", "totalSpend"],
            &["individual_usage", "plan", "total_spend"],
        ],
    )?;
    let limit = pick_first_number(
        raw_usage,
        &[
            &["individualUsage", "plan", "limit"],
            &["individual_usage", "plan", "limit"],
            &["planUsage", "limit"],
            &["plan_usage", "limit"],
        ],
    )?;
    if limit <= 0.0 {
        return None;
    }
    Some((used / limit) * 100.0)
}

pub(super) fn pick_first_number(value: &Value, paths: &[&[&str]]) -> Option<f64> {
    for path in paths {
        if let Some(parsed) = get_nested_value(value, path).and_then(as_f64) {
            return Some(parsed);
        }
    }
    None
}

pub(super) fn pick_first_string(value: &Value, paths: &[&[&str]]) -> Option<String> {
    for path in paths {
        if let Some(text) = get_nested_value(value, path).and_then(Value::as_str) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn get_nested_value<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for key in path {
        current = current.get(*key)?;
    }
    Some(current)
}

fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn format_unix_timestamp(value: Option<i64>) -> String {
    let Some(raw) = value else {
        return "-".to_string();
    };
    if raw <= 0 {
        return "-".to_string();
    }

    let seconds = if raw > 10_000_000_000 {
        raw / 1000
    } else {
        raw
    };
    let Some(dt) = chrono::DateTime::from_timestamp(seconds, 0) else {
        return "-".to_string();
    };
    dt.to_rfc3339()
}
