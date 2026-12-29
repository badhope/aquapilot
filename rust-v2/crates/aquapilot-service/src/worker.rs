//! Durable single-worker experiment executor.

use std::thread;
use std::time::Duration;

use crate::runner::{run, ExperimentRequest, RunError};
use crate::store::Store;

pub fn spawn_worker(store: Store) -> thread::JoinHandle<()> {
    thread::Builder::new()
        .name("aquapilot-experiment-worker".to_owned())
        .spawn(move || worker_loop(store))
        .expect("failed to spawn experiment worker")
}

fn worker_loop(store: Store) {
    loop {
        match store.claim_next() {
            Ok(Some(record)) => {
                let id = record.id.clone();
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    execute(&store, record)
                }));
                if outcome.is_err() {
                    tracing::error!(experiment = %id, "experiment worker panicked");
                    persist_failure(
                        &store,
                        &id,
                        "experiment worker panicked; inspect the service log and retry",
                    );
                }
            }
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(error) => {
                tracing::error!(error = %error, "failed to claim experiment");
                thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

fn execute(store: &Store, record: crate::store::ExperimentRecord) {
    let id = record.id.clone();
    let request: ExperimentRequest = match serde_json::from_str(&record.request_json) {
        Ok(request) => request,
        Err(error) => {
            persist_failure(store, &id, &format!("stored request is invalid: {error}"));
            return;
        }
    };
    // Long models call this cancel check on every integration step, while
    // their progress callback may only fire before and after the whole run.
    // Touch the running row at most every 5 s from here so the queue watchdog
    // sees steady liveness instead of mistaking a busy worker for a hang.
    let last_heartbeat = std::cell::Cell::new(0_i64);
    let cancel = || {
        let now = unix_now();
        if now.saturating_sub(last_heartbeat.get()) >= 5 {
            last_heartbeat.set(now);
            let _ = store.touch_running(&id);
        }
        store.is_cancel_requested(&id).unwrap_or(false)
    };
    let progress = |value: f64| {
        let _ = store.set_progress(&id, value);
    };
    tracing::info!(experiment = %id, model = %record.model, "experiment started");
    match run(&request, &cancel, &progress) {
        Ok(result) => {
            let result_json = match serde_json::to_string(&result.snapshot) {
                Ok(json) => json,
                Err(error) => {
                    persist_failure(store, &id, &format!("result serialization failed: {error}"));
                    return;
                }
            };
            let samples_json = match serde_json::to_string(&result.samples) {
                Ok(json) => json,
                Err(error) => {
                    persist_failure(store, &id, &format!("sample serialization failed: {error}"));
                    return;
                }
            };
            if store.is_cancel_requested(&id).unwrap_or(false) {
                let _ = store.finish_cancelled(&id);
                tracing::info!(experiment = %id, "experiment cancelled at end of run");
            } else {
                let mut committed = false;
                let mut last_error = None;
                for attempt in 0..3 {
                    match store.finish_success(&id, &result_json, &samples_json) {
                        Ok(true) => {
                            committed = true;
                            tracing::info!(experiment = %id, "experiment succeeded");
                            break;
                        }
                        Ok(false) => {
                            let _ = store.finish_cancelled(&id);
                            tracing::info!(experiment = %id, "experiment cancelled at commit");
                            break;
                        }
                        Err(error) => {
                            last_error = Some(error);
                            if attempt < 2 {
                                thread::sleep(Duration::from_millis(200 * (attempt + 1) as u64));
                            }
                        }
                    }
                }
                if let Some(error) = last_error.filter(|_| !committed) {
                    tracing::error!(experiment = %id, error = %error, "failed to persist result");
                    // Leaving a `running` row forever is worse than a truthful
                    // failure: the result is already known but could not be
                    // committed. Try to close the row so the queue advances.
                    persist_failure(
                        store,
                        &id,
                        &format!("result produced but could not be persisted: {error}"),
                    );
                }
            }
        }
        Err(RunError::Cancelled) => {
            let _ = store.finish_cancelled(&id);
            tracing::info!(experiment = %id, "experiment cancelled");
        }
        Err(error) => {
            if store.is_cancel_requested(&id).unwrap_or(false) {
                let _ = store.finish_cancelled(&id);
                tracing::info!(experiment = %id, "experiment cancelled after model error");
            } else {
                persist_failure(store, &id, &error.to_string());
                tracing::warn!(experiment = %id, error = %error, "experiment failed");
            }
        }
    }
}

/// Close a failed experiment even if SQLite is briefly busy or in WAL
/// recovery. Leaving the row `running` forever would stall the queue.
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn persist_failure(store: &Store, id: &str, error: &str) {
    for attempt in 0..3 {
        if store.finish_failure(id, error).is_ok() {
            return;
        }
        if attempt < 2 {
            thread::sleep(Duration::from_millis(200 * (attempt + 1) as u64));
        }
    }
    tracing::error!(experiment = %id, "could not persist failure state after retries");
}
