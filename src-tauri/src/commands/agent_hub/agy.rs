//! What Antigravity's own program offers: its models, its quota, and how a message is started.
use serde_json::{json, Value};

/// How long a model thinks, from least to most.
const LEVELS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

/// Said to the program itself: with this it can look at files but neither change them nor run anything.
/// Its own plan mode is no use here. It is ignored while slash commands are off, and with them on
/// every question is answered with a plan to approve.
const LOOK_ONLY: &str = r#"{"permissions":{"deny":["write_file(*)","command(*)"]}}"#;

fn plain(id: &str) -> bool {
    id.len() <= 100
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
/// `agy models` prints one row per level of thinking: an id, a tab and a name. Here a model is one row.
pub(super) fn models(text: &str) -> Vec<Value> {
    let mut rows: Vec<(String, String, Vec<usize>)> = Vec::new();
    for (id, label) in text.lines().filter_map(|line| line.trim_end().split_once('\t')) {
        let (id, label) = (id.trim(), label.trim());
        if !plain(id) || label.is_empty() {
            continue;
        }
        let level = id.rsplit_once('-').and_then(|(base, end)| LEVELS.iter().position(|l| *l == end).map(|at| (base, at)));
        let base = level.map_or(id, |(base, _)| base);
        let name = match label.rsplit_once(" (") {
            Some((name, _)) if level.is_some() => name,
            _ => label,
        };
        let at = rows.iter().position(|row| row.0 == base).unwrap_or_else(|| {
            rows.push((base.to_owned(), name.to_owned(), vec![]));
            rows.len() - 1
        });
        rows[at].2.extend(level.map(|(_, at)| at));
    }
    rows.into_iter()
        .map(|(id, label, mut levels)| {
            levels.sort_unstable();
            levels.dedup();
            json!({"id":id,"label":label,"efforts":levels.iter().map(|at| LEVELS[*at]).collect::<Vec<_>>(),"tiers":[]})
        })
        .collect()
}
/// The quota of each group of models from `agy usage --json`, the hours before the week.
pub(super) fn limits(data: &Value) -> Vec<Value> {
    let groups = data["command"]["data"]["groups"].as_array().map(Vec::as_slice).unwrap_or_default();
    groups
        .iter()
        .filter_map(|group| {
            let buckets = group["buckets"].as_array()?;
            let window = |name: &str, minutes: u32| {
                let found = buckets.iter().find(|b| b["window"] == name)?;
                let left = found["remaining_fraction"].as_f64()?.clamp(0.0, 1.0);
                let reset = found["reset_time"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map_or(0, |t| t.timestamp());
                Some(json!({"used":((1.0 - left) * 100.0).round(),"minutes":minutes,"reset":reset}))
            };
            let quota: Vec<Value> = [window("5h", 300), window("weekly", 10080)].into_iter().flatten().collect();
            let names = group["description"].as_str().and_then(|d| d.split_once(':')).map_or("", |(_, names)| names);
            let names: Vec<&str> = names.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
            (!quota.is_empty()).then(|| json!({"name":group["name"],"models":names,"quota":quota}))
        })
        .collect()
}
/// How one message is started. `read` lets it look and answer only.
pub(super) fn arguments(read: bool, thread: &str, model: &str, effort: &str) -> Result<Vec<String>, String> {
    let mut args = vec!["--input-format", "stream-json", "--output-format", "stream-json", "--disable-slash-commands"];
    args.extend(if read { ["--settings", LOOK_ONLY] } else { ["--mode", "accept-edits"] });
    if !thread.is_empty() {
        args.extend(["--conversation", thread]);
    }
    if !model.is_empty() {
        if !plain(model) {
            return Err("Tên mô hình không đúng.".into());
        }
        args.extend(["--model", model]);
    }
    if !effort.is_empty() {
        if !LEVELS.contains(&effort) {
            return Err("Mức suy luận không đúng.".into());
        }
        args.extend(["--effort", effort]);
    }
    Ok(args.into_iter().map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_model_with_its_levels_instead_of_a_row_per_level() {
        let text = "Fetching available models...\ngemini-4-neon-high\tGemini Neon (High)\r\ngemini-4-neon-xhigh\tGemini Neon (XHigh)\n\
            gemini-4-neon-low\tGemini Neon (Low)\ngemini-pro-orchestrator-neon\tOrchestrator (Neon)\nclaude-opus-5-5-low\tClaude Opus 5.5 (Low)\n";
        assert_eq!(models(text), vec![
            json!({"id":"gemini-4-neon","label":"Gemini Neon","efforts":["low","high","xhigh"],"tiers":[]}),
            json!({"id":"gemini-pro-orchestrator-neon","label":"Orchestrator (Neon)","efforts":[],"tiers":[]}),
            json!({"id":"claude-opus-5-5","label":"Claude Opus 5.5","efforts":["low"],"tiers":[]}),
        ]);
        assert!(models("error: not signed in\n").is_empty());
        assert!(models("-x\tName\nbad id\tName\n").is_empty());
    }
    #[test]
    fn quota_is_read_for_each_group_with_the_hours_first() {
        let data = json!({"command":{"data":{"groups":[{"name":"Gemini Models","description":"Models within this group: Gemini Neon, Orchestrator (Neon)","buckets":[
            {"window":"weekly","remaining_fraction":0.3196,"reset_time":"2026-12-31T08:20:09Z"},
            {"window":"5h","remaining_fraction":0.95,"reset_time":"2026-12-28T11:20:24Z"},
            {"window":"yearly","remaining_fraction":1.0}]},{"name":"Empty","buckets":[]}]}}});
        assert_eq!(limits(&data), vec![json!({"name":"Gemini Models","models":["Gemini Neon","Orchestrator (Neon)"],"quota":[
            {"used":5.0,"minutes":300,"reset":1798456824},{"used":68.0,"minutes":10080,"reset":1798705209}]})]);
        assert!(limits(&json!({"status":"ERROR"})).is_empty());
    }
    #[test]
    fn read_only_really_is_read_only() {
        // Its plan mode is ignored while slash commands are off: a session set to look only wrote files.
        let read = arguments(true, "", "", "").unwrap();
        let rules: Value = serde_json::from_str(&read[read.iter().position(|x| x == "--settings").unwrap() + 1]).unwrap();
        assert_eq!(rules, json!({"permissions":{"deny":["write_file(*)","command(*)"]}}));
        assert!(!read.iter().any(|x| x == "--mode"));
        let work = arguments(false, "t1", "gemini-4-neon", "high").unwrap();
        assert!(work.iter().any(|x| x == "--disable-slash-commands") && work.join(" ").contains("--mode accept-edits"));
        assert!(work.join(" ").ends_with("--conversation t1 --model gemini-4-neon --effort high"));
        assert!(!arguments(false, "", "", "").unwrap().iter().any(|x| x == "--model" || x == "--effort"));
    }
    #[test]
    fn a_model_or_level_is_never_another_argument() {
        for (model, effort) in [("--dangerously-skip-permissions", ""), ("a b", ""), ("", "cao"), ("", "--mode")] {
            assert!(arguments(false, "", model, effort).is_err());
        }
    }
}
