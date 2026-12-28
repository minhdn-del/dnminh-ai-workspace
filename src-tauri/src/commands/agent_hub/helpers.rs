//! Helpers an AI opens by itself: Claude Code's subagents and Codex's agents.
//!
//! They are not sessions of the Workspace, and the CLI says little about them:
//! a tool call that ends at once, then steps that belong to nobody. Here each
//! one becomes a single entry with a name, what it is doing and what it reported.
use super::*;
use std::collections::HashSet;

/// `started` opens an entry or puts it back to work, `output` says what it does now, the rest ends it.
fn event(item: &str, state: &str, text: &str, detail: &str) -> Value {
    let mut v = json!({"type":"helper","item":item,"state":state,"text":activity::line(text)});
    if !detail.trim().is_empty() { v["detail"] = json!(activity::end(detail.trim())); }
    v
}
/// "soat_bao_mat" in "/root/soat_bao_mat" is how Codex names a helper.
fn named(path: &str) -> String {
    path.rsplit('/').next().unwrap_or_default().replace(['_', '-'], " ").trim().to_owned()
}

#[derive(Default)]
pub(super) struct Crew {
    /// The entry behind each name a CLI uses for a helper: its task, the tool call that opened it, its thread.
    entries: HashMap<String, String>,
    working: HashSet<String>,
    /// Those that go on after the tool call that opened them has returned.
    apart: HashSet<String>,
    /// The last thing each one said, which is its report.
    said: HashMap<String, String>,
}
impl Crew {
    pub(super) fn working(&self) -> bool { !self.working.is_empty() }
    /// Whether the end of this tool call is an entry's, not a step's.
    pub(super) fn opened(&self, call: &str) -> bool { self.entries.get(call).is_some_and(|entry| entry == call) }

    fn begin(&mut self, item: &str, name: &str, detail: &str) -> Value {
        self.entries.insert(item.to_owned(), item.to_owned());
        self.working.insert(item.to_owned());
        event(item, "started", name, detail)
    }
    fn finish(&mut self, item: &str, state: &str, report: &str) -> Option<Value> {
        self.working.remove(item).then(|| event(item, state, "", report))
    }

    /// Claude Code calls the tool that opens a helper.
    pub(super) fn call(&mut self, id: &str, input: &Value) -> Value {
        self.begin(id, field(input, "description"), field(input, "prompt"))
    }
    /// A step of a helper: `parent` is the call that opened it.
    pub(super) fn step(&self, parent: &str, text: &str) -> Option<Value> {
        self.entries.get(parent).map(|entry| event(entry, "output", text.trim_start_matches("↳ "), ""))
    }
    /// The call that opened a helper returned. One that works apart goes on.
    pub(super) fn returned(&mut self, id: &str, failed: bool, report: &str) -> Option<Value> {
        if self.apart.contains(id) && !failed { return None; }
        self.finish(id, if failed { "failed" } else { "ended" }, report)
    }
    /// What Claude Code says about work of its own: `task_started`, `task_notification`.
    pub(super) fn task(&mut self, v: &Value) -> Option<Value> {
        let (task, call) = (field(v, "task_id"), field(v, "tool_use_id"));
        if task.is_empty() { return None; }
        match field(v, "subtype") {
            "task_started" if field(v, "task_type").contains("agent") => {
                // Asked for more, a helper goes on in the entry it already has.
                let known = self.entries.get(task).or_else(|| self.entries.get(call)).cloned();
                let item = known.clone().unwrap_or_else(|| task.to_owned());
                for name in [task, call] { if !name.is_empty() { self.entries.insert(name.to_owned(), item.clone()); } }
                if v["is_backgrounded"] == true { self.apart.insert(item.clone()); }
                if self.working.contains(&item) { return None; }
                let name = if known.is_some() { "" } else { field(v, "description") };
                self.working.insert(item.clone());
                Some(event(&item, "started", name, ""))
            }
            "task_notification" => {
                let item = self.entries.get(task).cloned()?;
                let state = match field(v, "status") { "completed" => "ended", "failed" => "failed", _ => "stopped" };
                self.finish(&item, state, field(v, "summary"))
            }
            _ => None,
        }
    }

    /// An item of the main Codex conversation that is about a helper. True when nothing else is to be shown for it.
    pub(super) fn item(&mut self, v: &Value, done: bool) -> (Vec<Value>, bool) {
        let mut out = vec![];
        match field(v, "type") {
            "subAgentActivity" => {
                let id = field(v, "agentThreadId");
                match field(v, "kind") {
                    "started" if !id.is_empty() && !self.entries.contains_key(id) => out.push(self.begin(id, &named(field(v, "agentPath")), "")),
                    kind @ ("completed" | "interrupted") => {
                        let report = self.said.remove(id).unwrap_or_default();
                        out.extend(self.finish(id, if kind == "completed" { "ended" } else { "stopped" }, &report));
                    }
                    _ => {}
                }
                (out, true)
            }
            "collabAgentToolCall" => {
                let opens = field(v, "tool") == "spawnAgent";
                if opens && done {
                    for id in v["receiverThreadIds"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                        if !self.entries.contains_key(id) {
                            let prompt = field(v, "prompt");
                            out.push(self.begin(id, prompt.lines().find(|line| !line.trim().is_empty()).unwrap_or_default(), prompt));
                        }
                    }
                }
                for (id, state) in v["agentsStates"].as_object().into_iter().flatten() {
                    let state_of = match field(state, "status") { "completed" => "ended", "errored" | "notFound" => "failed", "interrupted" | "shutdown" => "stopped", _ => continue };
                    let said = self.said.remove(id).unwrap_or_default();
                    let report = Some(field(state, "message")).filter(|text| !text.is_empty()).unwrap_or(&said).to_owned();
                    out.extend(self.finish(id, state_of, &report));
                }
                (out, opens && v["status"] != "failed")
            }
            _ => (out, false),
        }
    }
    /// What happens in the conversation of a Codex helper.
    pub(super) fn thread(&mut self, id: &str, method: &str, p: &Value) -> Option<Value> {
        if !self.entries.contains_key(id) { return None; }
        let item = &p["item"];
        match method {
            "turn/started" if self.working.insert(id.to_owned()) => Some(event(id, "started", "", "")),
            "item/started" => activity::item(item, false, "").filter(|row| row["type"] == "activity").and_then(|row| self.step(id, field(&row, "text"))),
            "item/completed" if item["type"] == "agentMessage" => { self.said.insert(id.to_owned(), field(item, "text").to_owned()); None }
            "turn/completed" => {
                let state = match field(&p["turn"], "status") { "completed" => "ended", "interrupted" => "stopped", _ => "failed" };
                let report = self.said.remove(id).unwrap_or_else(|| field(&p["turn"]["error"], "message").to_owned());
                self.finish(id, state, &report)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(call: &str, apart: bool) -> Value {
        json!({"type":"system","subtype":"task_started","task_id":"a09c","tool_use_id":call,"description":"Soát bảo mật","is_backgrounded":apart,"task_type":"local_agent"})
    }
    fn reported(call: &str, status: &str) -> Value {
        json!({"type":"system","subtype":"task_notification","task_id":"a09c","tool_use_id":call,"status":status,"summary":"Không có lỗi."})
    }

    // The order of events is the one Claude Code 2.1.358 was seen to send.
    #[test]
    fn a_claude_helper_works_on_after_the_call_that_opened_it_returned() {
        let mut crew = Crew::default();
        let row = crew.call("toolu_1", &json!({"description":"Soát bảo mật","prompt":"Đọc mã"}));
        assert_eq!((field(&row, "state"), field(&row, "text"), field(&row, "item")), ("started", "Soát bảo mật", "toolu_1"));
        assert_eq!(crew.task(&started("toolu_1", true)), None, "it is already there");
        assert_eq!(crew.returned("toolu_1", false, "Async agent launched successfully."), None);
        assert!(crew.working());
        let step = crew.step("toolu_1", "↳ $ npm test").unwrap();
        assert_eq!((field(&step, "state"), field(&step, "text")), ("output", "$ npm test"));
        let end = crew.task(&reported("toolu_1", "completed")).unwrap();
        assert_eq!((field(&end, "state"), field(&end, "detail"), field(&end, "item")), ("ended", "Không có lỗi.", "toolu_1"));
        assert!(!crew.working());
    }
    #[test]
    fn asked_for_more_it_goes_on_in_the_same_entry() {
        let mut crew = Crew::default();
        crew.call("toolu_1", &json!({"description":"Soát bảo mật"}));
        crew.task(&started("toolu_1", true));
        crew.task(&reported("toolu_1", "completed"));
        let again = crew.task(&started("toolu_9", true)).unwrap();
        assert_eq!((field(&again, "state"), field(&again, "item"), field(&again, "text")), ("started", "toolu_1", ""));
        assert_eq!(field(&crew.step("toolu_9", "Đọc a.rs").unwrap(), "item"), "toolu_1");
        assert_eq!(field(&crew.task(&reported("toolu_9", "killed")).unwrap(), "state"), "stopped");
    }
    #[test]
    fn a_helper_the_ai_waits_for_ends_once() {
        let mut crew = Crew::default();
        crew.call("toolu_1", &json!({"description":"Tìm chỗ sai"}));
        crew.task(&started("toolu_1", false));
        assert!(crew.task(&reported("toolu_1", "completed")).is_some());
        assert_eq!(crew.returned("toolu_1", false, "[Subagent hand-back] Không có lỗi."), None);
        // One that could not be opened ends with its call.
        crew.call("toolu_2", &json!({"description":"Hỏng"}));
        assert_eq!(field(&crew.returned("toolu_2", true, "Không mở được").unwrap(), "state"), "failed");
        assert!(crew.opened("toolu_2") && !crew.opened("toolu_3"));
    }
    #[test]
    fn a_command_left_running_is_no_helper() {
        let mut crew = Crew::default();
        assert_eq!(crew.task(&json!({"subtype":"task_started","task_id":"b1","tool_use_id":"toolu_4","task_type":"local_bash","is_backgrounded":true})), None);
        assert_eq!(crew.task(&json!({"subtype":"task_notification","task_id":"b1","status":"completed"})), None);
        assert!(!crew.working());
    }
    #[test]
    fn a_codex_helper_has_a_name_its_steps_and_a_report() {
        let mut crew = Crew::default();
        assert_eq!(crew.thread("t2", "turn/started", &json!({})), None, "not known to be a helper");
        let (rows, own) = crew.item(&json!({"type":"subAgentActivity","id":"i1","kind":"started","agentThreadId":"t2","agentPath":"/root/soat_bao_mat"}), true);
        assert!(own);
        assert_eq!((field(&rows[0], "state"), field(&rows[0], "text")), ("started", "soat bao mat"));
        let step = crew.thread("t2", "item/started", &json!({"item":{"id":"c1","type":"commandExecution","command":"npm test","commandActions":[]}})).unwrap();
        assert_eq!((field(&step, "item"), field(&step, "text")), ("t2", "$ npm test"));
        crew.thread("t2", "item/completed", &json!({"item":{"type":"agentMessage","text":"Không có lỗi."}}));
        let end = crew.thread("t2", "turn/completed", &json!({"turn":{"status":"completed"}})).unwrap();
        assert_eq!((field(&end, "state"), field(&end, "detail")), ("ended", "Không có lỗi."));
        assert!(crew.item(&json!({"type":"subAgentActivity","kind":"completed","agentThreadId":"t2"}), true).0.is_empty(), "it has ended already");
        assert_eq!(field(&crew.thread("t2", "turn/started", &json!({})).unwrap(), "state"), "started");
    }
    #[test]
    fn an_older_codex_names_a_helper_by_what_it_was_asked() {
        let mut crew = Crew::default();
        let (rows, own) = crew.item(&json!({"type":"collabAgentToolCall","tool":"spawnAgent","status":"completed","receiverThreadIds":["t3"],"prompt":"Soát phần đăng nhập\nChi tiết","agentsStates":{"t3":{"status":"running"}}}), true);
        assert!(own);
        assert_eq!((rows.len(), field(&rows[0], "text")), (1, "Soát phần đăng nhập"));
        let (rows, own) = crew.item(&json!({"type":"collabAgentToolCall","tool":"wait","status":"completed","receiverThreadIds":["t3"],"agentsStates":{"t3":{"status":"completed","message":"Xong"}}}), true);
        assert!(!own, "waiting is a step of the main conversation");
        assert_eq!((field(&rows[0], "state"), field(&rows[0], "detail")), ("ended", "Xong"));
    }
}
