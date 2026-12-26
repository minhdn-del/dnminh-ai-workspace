#[path = "../../../src-tauri/src/modules/claude_session_usage.rs"]
pub mod usage;
#[path = "../../../src-tauri/src/modules/claude_pricing.rs"]
pub mod claude_pricing;

#[cfg(test)]
mod tests {
    use super::usage::{query_roots, UsageQuery};
    use serde_json::json;
    use std::fs;

    fn line(id: &str, output: u64) -> String {
        json!({"type":"assistant","sessionId":"s1","timestamp":"2026-12-14T00:00:00Z",
          "message":{"id":id,"model":"claude-fixture","content":[{"text":"NEVER_RETURN_THIS"}],
            "usage":{"input_tokens":10,"output_tokens":output,"cache_read_input_tokens":60,"cache_creation_input_tokens":20}}}).to_string()
    }

    #[test]
    fn streamed_repeated_messages_and_copied_files_count_once_with_cache() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("one.jsonl"), format!("{}\n{}\n", line("m1", 2), line("m1", 10))).unwrap();
        fs::write(root.path().join("copy.jsonl"), format!("{}\n", line("m1", 10))).unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.request_count, 1);
        assert_eq!(r.totals.input_tokens, 90);
        assert_eq!(r.totals.total_tokens, 100);
        assert_eq!(r.totals.cached_input_tokens, 60);
        assert_eq!(r.totals.cache_write_tokens, 20);
        assert!(!serde_json::to_string(&r).unwrap().contains("NEVER_RETURN_THIS"));
    }

    #[test]
    fn usage_is_split_by_model_day_and_hour() {
        let root = tempfile::tempdir().unwrap();
        let known = line("m2", 20).replace("claude-fixture", "claude-opus-5-6");
        fs::write(root.path().join("one.jsonl"), format!("{}\n{known}\n", line("m1", 10))).unwrap();
        let from = chrono::DateTime::parse_from_rfc3339("2026-12-14T00:00:00Z").unwrap().timestamp();
        let day = UsageQuery { from_timestamp: Some(from), to_timestamp: Some(from + 3_600) };
        let r = query_roots(&[root.path().to_path_buf()], day).unwrap();
        assert_eq!(r.by_model.iter().map(|row| row.model.as_str()).collect::<Vec<_>>(), ["claude-opus-5-6", "claude-fixture"]);
        // 10 new, 60 read and 20 written tokens in, 20 out.
        assert!((r.by_model[0].estimated_cost_usd.unwrap() - 552.0 / 1_000_000.0).abs() < 1e-12);
        assert_eq!(r.by_model[1].estimated_cost_usd, None);
        assert_eq!(r.by_day.iter().map(|row| row.total_tokens).sum::<u64>(), 210);
        assert!(r.by_hour.iter().all(|row| row.key == from.to_string()));
        let all = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert!(all.by_hour.is_empty());
    }

    #[test]
    fn independent_responses_are_added_and_time_range_excludes_old_requests() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("one.jsonl"), format!("{}\n{}\n", line("m1", 10), line("m2", 20))).unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.request_count, 2);
        assert_eq!(r.totals.total_tokens, 210);
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery { from_timestamp: Some(1_800_000_000), to_timestamp: None }).unwrap();
        assert_eq!(r.request_count, 0);
    }

    #[test]
    fn missing_usage_is_not_a_measured_zero_and_incomplete_json_is_visible() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("one.jsonl"), "{\"type\":\"user\"}\n{\n").unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.request_count, 0);
        assert!(r.partial);
        assert_eq!(r.warning_count, 1);
    }

    #[test]
    fn genuine_zero_usage_is_a_measured_request() {
        let root = tempfile::tempdir().unwrap();
        let record = json!({"type":"assistant","sessionId":"s1","timestamp":"2026-12-14T00:00:00Z",
          "message":{"id":"m0","model":"claude-fixture","usage":{"input_tokens":0,"output_tokens":0}}});
        fs::write(root.path().join("one.jsonl"), format!("{record}\n")).unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.request_count, 1);
        assert_eq!(r.totals.total_tokens, 0);
        assert!(!r.partial);
    }

    #[test]
    fn credentials_and_non_jsonl_files_are_never_scanned() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("credentials.json"), line("m1", 10)).unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.files_scanned, 0);
        assert_eq!(r.request_count, 0);
    }

    #[test]
    fn negative_and_unsafe_counts_are_rejected_without_fake_tokens() {
        let root = tempfile::tempdir().unwrap();
        let invalid = line("m1", 10).replace("\"input_tokens\":10", "\"input_tokens\":-1");
        fs::write(root.path().join("one.jsonl"), format!("{invalid}\n")).unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.request_count, 0);
        assert!(r.partial);
    }

    #[test]
    fn oversized_lines_stop_at_a_bounded_read_and_do_not_parse_fragments() {
        let root = tempfile::tempdir().unwrap();
        let mut content = line("before", 10);
        content.push('\n');
        content.push_str(&"x".repeat(3 * 1024 * 1024));
        content.push('\n');
        content.push_str(&line("after", 10));
        fs::write(root.path().join("one.jsonl"), content).unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.request_count, 1);
        assert_eq!(r.totals.total_tokens, 100);
        assert!(r.partial);
    }

    #[test]
    fn a_replayed_response_keeps_its_original_date() {
        let root = tempfile::tempdir().unwrap();
        let replay = line("same", 10).replace("2026-12-14T00:00:00Z", "2026-12-15T00:00:00Z");
        fs::write(root.path().join("one.jsonl"), format!("{}\n{replay}", line("same", 10))).unwrap();
        let from = chrono::DateTime::parse_from_rfc3339("2026-12-15T00:00:00Z").unwrap().timestamp();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery { from_timestamp: Some(from), to_timestamp: None }).unwrap();
        assert_eq!(r.request_count, 0);
        assert_eq!(r.records_found, 1);
    }

    #[cfg(unix)]
    #[test]
    fn links_cannot_expand_the_scan_beyond_a_projects_root() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("one.jsonl"), line("m1", 10)).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("outside")).unwrap();
        let r = query_roots(&[root.path().to_path_buf()], UsageQuery::default()).unwrap();
        assert_eq!(r.request_count, 0);
        assert_eq!(r.files_scanned, 0);
    }
}
