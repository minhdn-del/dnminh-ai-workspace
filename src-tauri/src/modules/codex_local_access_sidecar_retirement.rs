
struct RetiredSidecar {
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<()>,
}

fn retired_sidecars() -> &'static Mutex<Vec<RetiredSidecar>> {
    static VALUE: OnceLock<Mutex<Vec<RetiredSidecar>>> = OnceLock::new();
    VALUE.get_or_init(|| Mutex::new(Vec::new()))
}

async fn stop_retired_sidecars() {
    let retired = retired_sidecars()
        .lock()
        .map(|mut value| std::mem::take(&mut *value))
        .unwrap_or_default();
    // Signal all children first so their bounded shutdowns run concurrently.
    let tasks: Vec<_> = retired
        .into_iter()
        .map(|entry| {
            let _ = entry.stop.send(());
            entry.task
        })
        .collect();
    for task in tasks {
        let _ = task.await;
    }
}

