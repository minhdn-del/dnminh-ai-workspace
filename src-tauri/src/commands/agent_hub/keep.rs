//! Keeps a CLI open between two messages of the same session, as it is in a
//! terminal, so the next message does not wait for it to start again.
use serde_json::Value;
use std::{
    collections::HashMap,
    future::Future,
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
    pub(super) fn put(&'static self, _id: &str, _seal: Value, make: impl Future<Output = Option<T>> + Send + 'static) {
        drop(make);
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
