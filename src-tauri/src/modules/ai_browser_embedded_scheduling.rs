//! Scheduling shared by the native host and portable regression tests. A cold
//! operation's async mutex must not delay dispatch of an already-owned warm
//! renderer. Actual completion still depends on the native GUI event loop.
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

pub async fn activate_with_warm_fast_path<T, Warm, WarmFuture, Serialized, SerializedFuture>(
    operations: &tokio::sync::Mutex<()>,
    try_warm: Warm,
    serialized: Serialized,
) -> Result<T, String>
where
    Warm: FnOnce() -> WarmFuture,
    WarmFuture: Future<Output = Result<Option<T>, String>>,
    Serialized: FnOnce() -> SerializedFuture,
    SerializedFuture: Future<Output = Result<T, String>>,
{
    if let Some(value) = try_warm().await? {
        return Ok(value);
    }
    let _operation = operations.lock().await;
    serialized().await
}

/// Reference counts, rather than a set: duplicate release requests must not
/// clear each other's protection while another native close is still queued.
#[derive(Default)]
pub struct PendingCloses {
    counts: Mutex<HashMap<String, usize>>,
}

impl PendingCloses {
    pub fn register(self: &Arc<Self>, profile: &str) -> Result<PendingClose, String> {
        let mut counts = self.counts.lock().map_err(|_| "AI_BROWSER_EMBEDDED_BUSY")?;
        *counts.entry(profile.to_string()).or_default() += 1;
        Ok(PendingClose {
            owner: self.clone(),
            profile: profile.to_string(),
        })
    }

    pub fn contains(&self, profile: &str) -> bool {
        // A poisoned bookkeeping lock must fail closed, never expose a renderer
        // whose release may still be pending.
        self.counts
            .lock()
            .map(|counts| counts.contains_key(profile))
            .unwrap_or(true)
    }
}

pub struct PendingClose {
    owner: Arc<PendingCloses>,
    profile: String,
}

impl Drop for PendingClose {
    fn drop(&mut self) {
        if let Ok(mut counts) = self.owner.counts.lock() {
            if let Some(count) = counts.get_mut(&self.profile) {
                *count -= 1;
                if *count == 0 {
                    counts.remove(&self.profile);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::sync::{oneshot, Mutex as AsyncMutex};

    #[tokio::test]
    async fn warm_activation_completes_while_cold_creation_holds_the_lock() {
        let operations = AsyncMutex::new(());
        let _slow_cold_creation = operations.lock().await;
        let warm = tokio::time::timeout(
            Duration::from_millis(100),
            activate_with_warm_fast_path(
                &operations,
                || async { Ok(Some("existing-controller")) },
                || async {
                    panic!("a warm activation must not enter the cold queue");
                },
            ),
        )
        .await
        .expect("warm activation waited for unrelated cold creation")
        .unwrap();
        assert_eq!(warm, "existing-controller");
    }

    #[tokio::test]
    async fn cold_activation_still_waits_for_serialized_creation() {
        let operations = Arc::new(AsyncMutex::new(()));
        let cold_guard = operations.lock().await;
        let target = operations.clone();
        let (attempted, observed) = oneshot::channel();
        let mut queued = tokio::spawn(async move {
            activate_with_warm_fast_path(
                &target,
                || async {
                    let _ = attempted.send(());
                    Ok(None::<&'static str>)
                },
                || async { Ok("new-controller") },
            )
            .await
        });
        observed.await.unwrap();
        assert!(tokio::time::timeout(Duration::from_millis(25), &mut queued)
            .await
            .is_err());
        drop(cold_guard);
        assert_eq!(queued.await.unwrap().unwrap(), "new-controller");
    }

    #[tokio::test]
    async fn queued_close_excludes_warm_fast_path_without_blocking_other_profiles() {
        let pending = Arc::new(PendingCloses::default());
        let first = pending.register("a").unwrap();
        let second = pending.register("a").unwrap();
        drop(first);
        assert!(pending.contains("a"));
        assert!(!pending.contains("b"));
        let operations = Arc::new(AsyncMutex::new(()));
        let close_operation = operations.lock().await;
        let state = pending.clone();
        let target = operations.clone();
        let (attempted, observed) = oneshot::channel();
        let mut activation = tokio::spawn(async move {
            activate_with_warm_fast_path(
                &target,
                || async {
                    let _ = attempted.send(());
                    Ok((!state.contains("a")).then_some("old-controller"))
                },
                || async { Ok("controller-after-close") },
            )
            .await
        });
        observed.await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(25), &mut activation)
                .await
                .is_err()
        );
        let b = activate_with_warm_fast_path(
            &operations,
            || async { Ok((!pending.contains("b")).then_some("warm-b")) },
            || async {
                panic!("unrelated warm profile must not wait for A's close");
            },
        )
        .await
        .unwrap();
        assert_eq!(b, "warm-b");
        drop(second);
        drop(close_operation);
        assert_eq!(activation.await.unwrap().unwrap(), "controller-after-close");
        assert!(!pending.contains("a"));
    }

    #[test]
    fn close_guard_lives_with_queued_callback_after_caller_stops_waiting() {
        let pending = Arc::new(PendingCloses::default());
        let guard = pending.register("a").unwrap();
        let (respond, waiting_caller) = std::sync::mpsc::channel::<()>();
        let queued_callback = move || {
            let _until_native_close_finishes = guard;
            let _ = respond.send(());
        };
        drop(waiting_caller); // Caller timeout does not release the queued close.
        assert!(pending.contains("a"));
        queued_callback();
        assert!(!pending.contains("a"));
        let cancelled = pending.register("a").unwrap();
        let discarded_callback = move || drop(cancelled);
        drop(discarded_callback); // A discarded GUI task cannot close anything later.
        assert!(!pending.contains("a"));
    }
}
