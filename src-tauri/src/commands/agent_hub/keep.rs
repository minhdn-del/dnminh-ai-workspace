//! Keeps a CLI open between two messages of the same session, as it is in a
//! terminal, so the next message does not wait for it to start again.
use serde_json::Value;
use std::{
    collections::HashMap,
    future::Future,
    path::{Path, PathBuf},
    pin::pin,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::{
    sync::oneshot,
    time::{sleep_until, Instant},
};

/// Something that can wait on the shelf.
pub(super) trait Held: Send + 'static {
    /// Looks after it while nobody uses it, and returns when it can no longer
    /// be used. The wait may be dropped at any point.
    fn rest(&mut self) -> impl Future<Output = ()> + Send;
}
/// Size and time of a file. Its content is never read here.
type Stamp = (u64, std::time::SystemTime);
fn stamp(path: &Path) -> Option<Stamp> {
    let about = std::fs::metadata(path).ok()?;
    Some((about.len(), about.modified().ok()?))
}
/// The files an open CLI has already read. When one of them has changed, a new
/// CLI would answer differently, so the open one no longer serves.
pub(super) struct Marks {
    /// Settings, sign-in and instructions, as they were when the CLI opened.
    read: Vec<(PathBuf, Option<Stamp>)>,
    /// Where the conversation is saved, and what this CLI left there.
    saved: PathBuf,
    left: Option<Stamp>,
    settled: bool,
    since: Instant,
}
impl Marks {
    pub(super) fn new(files: Vec<PathBuf>, saved: PathBuf) -> Self {
        let read = files.into_iter().map(|path| { let now = stamp(&path); (path, now) }).collect();
        Self { read, saved, left: None, settled: false, since: Instant::now() }
    }
    /// The CLI goes to wait. Its conversation file may have moved with a new conversation.
    pub(super) fn park(&mut self, saved: Option<PathBuf>) {
        if let Some(saved) = saved { self.saved = saved; }
        (self.left, self.settled, self.since) = (None, false, Instant::now());
    }
    /// Notes what the conversation file is like once the CLI has finished writing to it.
    pub(super) async fn settle(&mut self) {
        if self.settled { std::future::pending::<()>().await; }
        sleep_until(self.since + Duration::from_secs(2)).await;
        self.settled = true;
        self.left = stamp(&self.saved);
    }
    pub(super) fn same(&self) -> bool {
        self.read.iter().all(|(path, then)| stamp(path) == *then) && (self.left.is_none() || stamp(&self.saved) == self.left)
    }
}
struct Kept<T> {
    /// What it was opened with. It only serves a message that asks for the same.
    seal: Value,
    nr: u64,
    used: Arc<Mutex<Instant>>,
    call: oneshot::Sender<()>,
    back: oneshot::Receiver<T>,
}
pub(super) struct Shelf<T> {
    kept: Mutex<(u64, HashMap<String, Kept<T>>)>,
    room: usize,
    rest: Duration,
}
fn hold<V>(lock: &Mutex<V>) -> MutexGuard<'_, V> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}
impl<T: Held> Shelf<T> {
    /// At most `room` things wait here, each for `rest` after it was last used.
    pub(super) fn new(room: usize, rest: Duration) -> Self {
        Self { kept: Default::default(), room, rest }
    }
    /// Whether one that fits is waiting. It then waits its full time again.
    pub(super) fn touch(&self, id: &str, seal: &Value) -> bool {
        match hold(&self.kept).1.get(id) {
            Some(kept) if kept.seal == *seal => {
                *hold(&kept.used) = Instant::now();
                true
            }
            _ => false,
        }
    }
    /// Puts what `make` opens on the shelf, in place of what the session had there.
    pub(super) fn put(&'static self, id: &str, seal: Value, make: impl Future<Output = Option<T>> + Send + 'static) {
        let (call, mut called) = oneshot::channel();
        let (give, back) = oneshot::channel();
        let used = Arc::new(Mutex::new(Instant::now()));
        let nr = {
            let mut shelf = hold(&self.kept);
            shelf.0 += 1;
            let nr = shelf.0;
            shelf.1.insert(id.to_owned(), Kept { seal, nr, used: used.clone(), call, back });
            while shelf.1.len() > self.room {
                let oldest = shelf.1.iter().min_by_key(|(_, kept)| (*hold(&kept.used), kept.nr)).map(|(id, _)| id.clone());
                if let Some(oldest) = oldest { shelf.1.remove(&oldest); }
            }
            nr
        };
        let id = id.to_owned();
        tokio::spawn(async move {
            let mut wanted = false;
            let mut make = pin!(make);
            // Taken off the shelf without being asked for: whatever is open is closed by dropping it.
            let held = loop {
                tokio::select! {
                    held = &mut make => break held,
                    word = &mut called, if !wanted => match word { Ok(()) => wanted = true, Err(_) => return },
                }
            };
            if let Some(mut held) = held {
                while !wanted {
                    let until = *hold(&used) + self.rest;
                    tokio::select! {
                        word = &mut called => match word { Ok(()) => wanted = true, Err(_) => return },
                        _ = held.rest() => break,
                        _ = sleep_until(until) => if *hold(&used) + self.rest <= Instant::now() { break },
                    }
                }
                if wanted {
                    let _ = give.send(held);
                    return;
                }
            }
            let mut shelf = hold(&self.kept);
            if shelf.1.get(&id).is_some_and(|kept| kept.nr == nr) { shelf.1.remove(&id); }
        });
    }
    /// Hands back what waits for this session. One opened with anything else is closed.
    pub(super) async fn take(&self, id: &str, seal: &Value) -> Option<T> {
        let kept = hold(&self.kept).1.remove(id)?;
        if kept.seal != *seal { return None; }
        kept.call.send(()).ok()?;
        kept.back.await.ok()
    }
    /// Closes everything the condition names.
    pub(super) fn close(&self, gone: impl Fn(&str, &Value) -> bool) {
        hold(&self.kept).1.retain(|id, kept| !gone(id, &kept.seal));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::time::sleep;

    struct Thing {
        name: &'static str,
        gone: Arc<AtomicBool>,
        ends: bool,
    }
    impl Drop for Thing {
        fn drop(&mut self) { self.gone.store(true, Ordering::SeqCst); }
    }
    impl Held for Thing {
        async fn rest(&mut self) {
            if !self.ends { std::future::pending::<()>().await }
        }
    }
    fn shelf(room: usize, rest: u64) -> &'static Shelf<Thing> {
        Box::leak(Box::new(Shelf::new(room, Duration::from_millis(rest))))
    }
    fn thing(name: &'static str) -> (Thing, Arc<AtomicBool>) {
        let gone = Arc::new(AtomicBool::new(false));
        (Thing { name, gone: gone.clone(), ends: false }, gone)
    }
    async fn closed(gone: &AtomicBool) -> bool {
        for _ in 0..100 {
            if gone.load(Ordering::SeqCst) { return true; }
            sleep(Duration::from_millis(10)).await;
        }
        false
    }

    #[tokio::test]
    async fn a_changed_setting_or_a_conversation_continued_elsewhere_needs_a_new_process() {
        let dir = std::env::temp_dir().join(format!("dnminh-keep-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (settings, missing, talk) = (dir.join("config.toml"), dir.join("AGENTS.md"), dir.join("talk.jsonl"));
        std::fs::write(&settings, "a").unwrap();
        std::fs::write(&talk, "1").unwrap();
        let mut marks = Marks::new(vec![settings.clone(), missing.clone()], PathBuf::new());
        assert!(marks.same());
        marks.park(Some(talk.clone()));
        // The CLI may still be writing the end of its own turn.
        std::fs::write(&talk, "1 and 2").unwrap();
        assert!(marks.same());
        marks.settle().await;
        assert!(marks.same());
        std::fs::write(&talk, "1 and 2 and more from another window").unwrap();
        assert!(!marks.same());
        std::fs::write(&missing, "new instructions").unwrap();
        let marks = Marks::new(vec![settings.clone(), missing.clone()], talk.clone());
        assert!(marks.same());
        std::fs::write(&settings, "another account").unwrap();
        assert!(!marks.same());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[tokio::test]
    async fn the_next_message_gets_the_same_process_back_once() {
        let shelf = shelf(3, 60_000);
        let (one, gone) = thing("one");
        shelf.put("a", json!({"slot":"tk1"}), async { Some(one) });
        let back = shelf.take("a", &json!({"slot":"tk1"})).await.expect("kept");
        assert_eq!(back.name, "one");
        assert!(!gone.load(Ordering::SeqCst));
        assert!(shelf.take("a", &json!({"slot":"tk1"})).await.is_none());
    }
    #[tokio::test]
    async fn another_account_folder_or_access_never_gets_it() {
        let shelf = shelf(3, 60_000);
        let (one, gone) = thing("one");
        shelf.put("a", json!({"slot":"tk1","access":"full"}), async { Some(one) });
        assert!(!shelf.touch("a", &json!({"slot":"tk1","access":"read"})));
        assert!(shelf.take("a", &json!({"slot":"tk1","access":"read"})).await.is_none());
        assert!(closed(&gone).await, "a process opened with other rights must not stay");
        assert!(shelf.take("a", &json!({"slot":"tk1","access":"full"})).await.is_none());
    }
    #[tokio::test]
    async fn it_closes_when_nobody_comes_back_or_when_it_ends_by_itself() {
        let shelf = shelf(3, 80);
        let (one, gone) = thing("one");
        shelf.put("a", json!(1), async { Some(one) });
        assert!(closed(&gone).await);
        assert!(!shelf.touch("a", &json!(1)));
        let (mut two, gone) = thing("two");
        two.ends = true;
        shelf.put("b", json!(1), async { Some(two) });
        assert!(closed(&gone).await);
        sleep(Duration::from_millis(20)).await;
        assert!(!shelf.touch("b", &json!(1)));
    }
    #[tokio::test]
    async fn using_it_again_restarts_its_waiting_time() {
        let shelf = shelf(3, 400);
        let (one, gone) = thing("one");
        shelf.put("a", json!(1), async { Some(one) });
        for _ in 0..4 {
            sleep(Duration::from_millis(200)).await;
            assert!(shelf.touch("a", &json!(1)));
        }
        assert!(!gone.load(Ordering::SeqCst));
        assert!(closed(&gone).await);
    }
    #[tokio::test]
    async fn only_so_many_wait_and_the_one_unused_longest_leaves() {
        let shelf = shelf(2, 60_000);
        let ((one, gone_one), (two, gone_two), (three, _)) = (thing("one"), thing("two"), thing("three"));
        shelf.put("a", json!(1), async { Some(one) });
        shelf.put("b", json!(1), async { Some(two) });
        sleep(Duration::from_millis(30)).await;
        assert!(shelf.touch("a", &json!(1)));
        shelf.put("c", json!(1), async { Some(three) });
        assert!(closed(&gone_two).await);
        assert!(!gone_one.load(Ordering::SeqCst));
        assert!(shelf.touch("a", &json!(1)) && shelf.touch("c", &json!(1)) && !shelf.touch("b", &json!(1)));
    }
    #[tokio::test]
    async fn a_message_sent_while_it_is_opening_waits_for_it() {
        let shelf = shelf(3, 60_000);
        let (one, _) = thing("one");
        shelf.put("a", json!(1), async { sleep(Duration::from_millis(80)).await; Some(one) });
        assert_eq!(shelf.take("a", &json!(1)).await.map(|t| t.name), Some("one"));
        // One that could not open leaves the message to start its own.
        shelf.put("a", json!(1), async { sleep(Duration::from_millis(20)).await; None });
        assert!(shelf.take("a", &json!(1)).await.is_none());
    }
    #[tokio::test]
    async fn closing_reaches_what_waits_and_what_is_still_opening() {
        let shelf = shelf(3, 60_000);
        let ((one, gone_one), (two, gone_two)) = (thing("one"), thing("two"));
        shelf.put("a", json!({"slot":"tk1"}), async { Some(one) });
        shelf.put("b", json!({"slot":"tk1"}), async move { sleep(Duration::from_secs(60)).await; Some(two) });
        sleep(Duration::from_millis(30)).await;
        shelf.close(|_, seal| seal["slot"] == "tk1");
        assert!(closed(&gone_one).await && closed(&gone_two).await);
    }
}
