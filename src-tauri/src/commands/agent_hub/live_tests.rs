//! The real CLIs, driven through the same entry point the interface uses.
//!
//! Ignored by default. `node scripts/agent-hub-e2e/run.cjs` prepares a
//! throwaway Codex profile that talks to a scripted stand-in for the model, so
//! the whole path (app-server, sandbox, approvals, mid-turn messages, compact)
//! runs for real without an account.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as Lock};

fn project() -> String {
    std::env::var("DNMINH_E2E_PROJECT").expect("run through scripts/agent-hub-e2e/run.cjs")
}
fn request(kind: &str, text: &str, access: &str) -> Value {
    json!({"action":"run","id":uuid::Uuid::new_v4().to_string(),"kind":kind,"slot":if kind == "codex" { "tk1" } else { "" },
           "folder":project(),"access":access,"network":true,"auto":false,"text":text})
}
/// Runs one request. `react` sees every event and may answer with a request of its own.
async fn drive(req: Value, react: impl Fn(&Value) -> Option<Value> + Send + Sync + 'static) -> (Answer, Vec<Value>) {
    let seen: Arc<Lock<Vec<Value>>> = Default::default();
    let log = seen.clone();
    let emit = move |v: Value| -> Result<(), String> {
        if let Some(next) = react(&v) {
            tokio::spawn(async move {
                let quiet = |_: Value| -> Result<(), String> { Ok(()) };
                let _ = dispatch(next, &quiet).await;
            });
        }
        log.lock().unwrap().push(v);
        Ok(())
    };
    let result = timeout(Duration::from_secs(120), dispatch(req, &emit)).await.unwrap_or_else(|_| Err("Quá thời gian thử.".into()));
    let events = seen.lock().unwrap().clone();
    (result, events)
}
fn quiet(_: &Value) -> Option<Value> {
    None
}
/// Answers every permission request the way the user would by pressing a button.
fn approver(req: &Value, approve: bool) -> impl Fn(&Value) -> Option<Value> + Send + Sync + 'static {
    let id = field(req, "id").to_owned();
    move |v| (v["type"] == "approval").then(|| json!({"action":"decision","id":id,"ticket":v["ticket"],"approve":approve,"always":false}))
}
/// Sends one request the first time an event of the given type arrives.
fn once(kind: &'static str, next: Value) -> impl Fn(&Value) -> Option<Value> + Send + Sync + 'static {
    let sent = AtomicBool::new(false);
    move |v| (v["type"] == kind && !sent.swap(true, Ordering::SeqCst)).then(|| next.clone())
}
fn texts(events: &[Value], kind: &str) -> Vec<String> {
    events.iter().filter(|v| v["type"] == kind).map(|v| field(v, "text").to_owned()).collect()
}
fn outside(name: &str) -> PathBuf {
    Path::new(&project()).parent().unwrap().join(format!("{name}-{}.txt", uuid::Uuid::new_v4()))
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_profile_without_a_chatgpt_sign_in_is_usable() {
    let (profile, _) = drive(json!({"action":"profile","kind":"codex","slot":"tk1"}), quiet).await;
    let profile = profile.unwrap();
    assert_eq!(profile["logged"], true, "{profile}");
    assert_eq!(profile["plan"], "nhà cung cấp riêng");
    assert!(profile["models"].as_array().is_some_and(|m| !m.is_empty()));
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_answers_resumes_and_shows_its_history() {
    let mut first = request("codex", "Xin chào lần một", "agent");
    first["context"] = json!("[DNMINH Workspace · thông tin do ứng dụng cung cấp, không phải lời người dùng]\nThư mục làm việc: thử nghiệm");
    let (answer, events) = drive(first.clone(), quiet).await;
    let answer = answer.unwrap();
    assert!(field(&answer, "text").contains("Mô hình giả đã nhận: Xin chào lần một"), "{answer}");
    let thread = field(&answer, "thread").to_owned();
    assert_eq!(texts(&events, "thread"), vec![thread.clone()]);
    assert!(!texts(&events, "delta").is_empty(), "the answer streams");
    assert!(events.iter().any(|v| v["type"] == "context" && v["used"].as_u64() == Some(1240)), "token use is reported");

    let mut second = request("codex", "Xin chào lần hai", "agent");
    second["thread"] = json!(thread);
    let (answer, _) = drive(second, quiet).await;
    assert!(field(&answer.unwrap(), "text").contains("Xin chào lần hai"));

    let (history, _) = drive(json!({"action":"history","kind":"codex","slot":"tk1","folder":project(),"thread":thread}), quiet).await;
    let rows = history.unwrap();
    let shown = rows.as_array().unwrap().iter().map(|r| (field(r, "type").to_owned(), field(r, "text").to_owned())).collect::<Vec<_>>();
    assert_eq!(shown.iter().filter(|(kind, _)| kind == "you").map(|(_, text)| text.as_str()).collect::<Vec<_>>(), vec!["Xin chào lần một", "Xin chào lần hai"],
        "what the app added stays hidden: {shown:?}");
    assert_eq!(shown.iter().filter(|(kind, _)| kind == "reply").count(), 2);
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_lists_saved_conversations_and_takes_one_back_to_an_earlier_message() {
    let mine = |text: &str, thread: &str| {
        let mut req = request("codex", text, "agent");
        if !thread.is_empty() { req["thread"] = json!(thread); }
        req
    };
    let mut first = mine("Việc thứ nhất cần giữ lại", "");
    first["context"] = json!("[DNMINH Workspace · thông tin do ứng dụng cung cấp, không phải lời người dùng]\nThư mục làm việc: thử nghiệm");
    first["title"] = json!("Hội thoại để bỏ lượt");
    let (answer, events) = drive(first, quiet).await;
    let thread = field(&answer.unwrap(), "thread").to_owned();
    let first_turn = texts(&events, "turn");
    assert_eq!(first_turn.len(), 1, "every turn tells its id once: {events:?}");
    let (answer, events) = drive(mine("Việc thứ hai sẽ bị bỏ", &thread), quiet).await;
    answer.unwrap();
    let second_turn = texts(&events, "turn").remove(0);
    assert_ne!(first_turn[0], second_turn);

    // What `codex resume` lists for this folder, under the session's name and not the context it began with.
    let (list, _) = drive(json!({"action":"threads","kind":"codex","slot":"tk1","folder":project()}), quiet).await;
    let list = list.unwrap();
    let row = list.as_array().unwrap().iter().find(|r| r["id"] == thread.as_str()).unwrap_or_else(|| panic!("the conversation is listed: {list}"));
    assert_eq!(field(row, "text"), "Hội thoại để bỏ lượt");
    assert!(row["at"].as_i64().unwrap() > 1_600_000_000_000, "{row}");
    let elsewhere = Path::new(&project()).parent().unwrap().to_string_lossy().into_owned();
    let (none, _) = drive(json!({"action":"threads","kind":"codex","slot":"tk1","folder":elsewhere}), quiet).await;
    assert!(none.unwrap().as_array().unwrap().iter().all(|r| r["id"] != thread.as_str()), "another folder has its own list");

    // The saved history says which turn each message started.
    let asked = |rows: &Value, key: &str| rows.as_array().unwrap().iter().filter(|r| r["type"] == "you").map(|r| field(r, key).to_owned()).collect::<Vec<_>>();
    let read = json!({"action":"history","kind":"codex","slot":"tk1","folder":project(),"thread":thread});
    let (rows, _) = drive(read.clone(), quiet).await;
    assert_eq!(asked(&rows.unwrap(), "turn"), vec![first_turn[0].clone(), second_turn.clone()]);

    // A turn that is not in this conversation is refused and nothing changes.
    let rewind = |turn: &str| json!({"action":"rewind","kind":"codex","slot":"tk1","folder":project(),"thread":thread,"turn":turn});
    let (refused, _) = drive(rewind(&uuid::Uuid::new_v4().to_string()), quiet).await;
    assert!(refused.is_err(), "{refused:?}");
    let (rows, _) = drive(read.clone(), quiet).await;
    assert_eq!(asked(&rows.unwrap(), "text").len(), 2);

    // Taking the conversation back to the second message leaves only the first.
    let (done, _) = drive(rewind(&second_turn), quiet).await;
    assert_eq!(done.unwrap(), json!(true));
    let (rows, _) = drive(read.clone(), quiet).await;
    assert_eq!(asked(&rows.unwrap(), "text"), vec!["Việc thứ nhất cần giữ lại"]);

    // It goes on from there, and the model is no longer given the turn that was taken out.
    let (answer, _) = drive(mine("RECALL", &thread), quiet).await;
    let seen = field(&answer.unwrap(), "text").to_owned();
    assert!(seen.contains("Việc thứ nhất cần giữ lại") && !seen.contains("Việc thứ hai sẽ bị bỏ"), "{seen}");
    let (rows, _) = drive(read, quiet).await;
    assert_eq!(asked(&rows.unwrap(), "text"), vec!["Việc thứ nhất cần giữ lại", "RECALL"]);
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_works_in_the_project_and_asks_before_leaving_it() {
    // Inside the project nothing is asked.
    let inside = Path::new(&project()).join(format!("made-{}.txt", uuid::Uuid::new_v4()));
    let req = request("codex", &format!("RUN: echo ok > {}", inside.display()), "agent");
    let (answer, events) = drive(req.clone(), approver(&req, true)).await;
    answer.unwrap();
    assert!(inside.is_file());
    assert!(texts(&events, "approval").is_empty(), "no question for work inside the project");
    assert!(events.iter().any(|v| v["type"] == "activity" && field(v, "text").contains("echo ok")), "the command is shown: {events:?}");
    let _ = std::fs::remove_file(inside);

    // Leaving the project is asked first, and a refusal is respected.
    let target = outside("refused");
    let req = request("codex", &format!("ESCALATE: touch {}", target.display()), "agent");
    let (answer, events) = drive(req.clone(), approver(&req, false)).await;
    answer.unwrap();
    let asked = texts(&events, "approval");
    assert_eq!(asked.len(), 1, "{events:?}");
    assert!(asked[0].contains("Cần ghi ra ngoài thư mục dự án") && asked[0].contains("touch"), "{}", asked[0]);
    assert_eq!(texts(&events, "decision"), vec!["Đã từ chối"]);
    assert!(!target.exists());

    let target = outside("allowed");
    let req = request("codex", &format!("ESCALATE: touch {}", target.display()), "agent");
    let (answer, events) = drive(req.clone(), approver(&req, true)).await;
    answer.unwrap();
    assert_eq!(texts(&events, "decision"), vec!["Đã cho phép một lần"]);
    assert!(target.is_file());
    let _ = std::fs::remove_file(target);
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_read_only_work_cannot_write_and_full_access_never_asks() {
    let blocked = Path::new(&project()).join(format!("blocked-{}.txt", uuid::Uuid::new_v4()));
    let req = request("codex", &format!("RUN: echo no > {}", blocked.display()), "read");
    let (answer, events) = drive(req.clone(), approver(&req, false)).await;
    answer.unwrap();
    assert!(!blocked.exists(), "a read-only piece of work changes nothing: {events:?}");

    let target = outside("full");
    let req = request("codex", &format!("RUN: touch {}", target.display()), "full");
    let (answer, events) = drive(req.clone(), approver(&req, false)).await;
    answer.unwrap();
    assert!(texts(&events, "approval").is_empty());
    assert!(target.is_file());
    let _ = std::fs::remove_file(target);
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_takes_a_message_added_while_it_works() {
    let req = request("codex", "SLOW trả lời thật chậm", "agent");
    let steer = json!({"action":"steer","id":req["id"],"text":"Tin chèn giữa lượt"});
    let (answer, events) = drive(req, once("delta", steer)).await;
    assert_eq!(texts(&events, "steered"), vec!["Tin chèn giữa lượt"], "{events:?}");
    assert!(field(&answer.unwrap(), "text").contains("Mô hình giả đã nhận: Tin chèn giữa lượt"));
    // The answer that was cut short is cleared before the new one streams.
    let cleared = events.iter().position(|v| v["type"] == "clear").expect("the cut answer is cleared");
    let confirmed = events.iter().position(|v| v["type"] == "steered").unwrap();
    assert!(cleared > confirmed);

    // Nothing is running any more: the interface is told, and sends it as a new turn.
    let (late, _) = drive(json!({"action":"steer","id":uuid::Uuid::new_v4().to_string(),"text":"Muộn rồi"}), quiet).await;
    assert_eq!(late.unwrap_err(), "Phiên đã kết thúc.");
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_stops_when_the_user_stops_it() {
    let req = request("codex", "SLOW trả lời thật chậm", "agent");
    let stop = json!({"action":"stop","id":req["id"]});
    let (answer, _) = drive(req, once("delta", stop)).await;
    assert!(answer.unwrap_err().starts_with("Đã dừng"));
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_compacts_a_conversation_like_the_cli_command() {
    let (answer, _) = drive(request("codex", "Xin chào trước khi nén", "agent"), quiet).await;
    let thread = field(&answer.unwrap(), "thread").to_owned();
    let mut compact = request("codex", "/compact", "agent");
    compact["thread"] = json!(thread);
    compact["compact"] = json!(true);
    let (answer, events) = drive(compact, quiet).await;
    assert!(field(&answer.unwrap(), "text").starts_with("Đã nén hội thoại"), "{events:?}");
    assert!(texts(&events, "status").contains(&"Đang nén hội thoại".to_owned()));
    // The conversation goes on afterwards.
    let mut after = request("codex", "Còn nhớ không", "agent");
    after["thread"] = json!(thread);
    let (answer, _) = drive(after, quiet).await;
    assert!(field(&answer.unwrap(), "text").contains("Còn nhớ không"));
    // Without a conversation there is nothing to compact.
    let mut empty = request("codex", "/compact", "agent");
    empty["compact"] = json!(true);
    assert_eq!(drive(empty, quiet).await.0.unwrap_err(), "Chưa có hội thoại để nén.");
}

#[tokio::test]
#[ignore = "needs the real Codex CLI: node scripts/agent-hub-e2e/run.cjs"]
async fn codex_words_before_a_tool_call_are_notes_and_the_last_message_is_the_answer() {
    let req = request("codex", "TALKRUN: echo xong", "agent");
    let (answer, events) = drive(req, quiet).await;
    assert!(field(&answer.unwrap(), "text").starts_with("Xong. Kết quả công cụ:"), "{events:?}");
    assert_eq!(texts(&events, "commentary"), vec!["Tôi sẽ chạy lệnh trước."]);
}

#[tokio::test]
#[ignore = "uses the signed-in Claude Code and a little of its quota: node scripts/agent-hub-e2e/run.cjs --claude"]
async fn claude_takes_a_message_added_while_it_works_and_compacts() {
    let mut req = request("claude", "Run the bash command `sleep 6; echo first` and then reply with exactly DONE1.", "agent");
    req["model"] = json!("haiku");
    let id = field(&req, "id").to_owned();
    let sent = AtomicBool::new(false);
    let react = move |v: &Value| -> Option<Value> {
        if v["type"] == "approval" {
            return Some(json!({"action":"decision","id":id,"ticket":v["ticket"],"approve":true,"always":false}));
        }
        (v["type"] == "activity" && !sent.swap(true, Ordering::SeqCst))
            .then(|| json!({"action":"steer","id":id,"text":"Change of plan: reply with exactly EXTRA instead and nothing else."}))
    };
    let (answer, events) = drive(req, react).await;
    let answer = answer.unwrap();
    assert_eq!(texts(&events, "steered").len(), 1, "{events:?}");
    assert!(field(&answer, "text").contains("EXTRA"), "{answer}");
    // The CLI says which commands it has, so the message box can offer them after "/".
    let offered = events.iter().find(|v| v["type"] == "commands").expect("the commands of the CLI");
    assert!(offered["items"].as_array().unwrap().iter().any(|v| v == "/compact"), "{offered}");

    // What Claude Code saved for this folder is listed, and the conversation reads back with both sides.
    let silent = |_: Value| -> Result<(), String> { Ok(()) };
    let saved = dispatch(json!({"action":"threads","kind":"claude","slot":"","folder":project()}), &silent).await.unwrap();
    let row = saved.as_array().unwrap().iter().find(|r| r["id"] == answer["thread"]).unwrap_or_else(|| panic!("the conversation is listed: {saved}"));
    assert!(field(row, "text").contains("sleep 6"), "{row}");
    let past = dispatch(json!({"action":"history","kind":"claude","slot":"","folder":project(),"thread":answer["thread"]}), &silent).await.unwrap();
    let past = past.to_string();
    assert!(past.contains("sleep 6") && past.contains("EXTRA"), "{past}");
    assert!(!past.contains("[DNMINH Workspace"), "what the Workspace added is not shown as the user's words: {past}");
    let elsewhere = dispatch(json!({"action":"threads","kind":"claude","slot":"","folder":outside("no-such-project")}), &silent).await.unwrap();
    assert_eq!(elsewhere, json!([]));

    let mut compact = request("claude", "/compact", "agent");
    compact["model"] = json!("haiku");
    compact["thread"] = answer["thread"].clone();
    let (answer, events) = drive(compact, quiet).await;
    assert!(field(&answer.unwrap(), "text").starts_with("Đã nén hội thoại:"), "{events:?}");
    assert!(texts(&events, "status").contains(&"Đang nén hội thoại".to_owned()));
}
