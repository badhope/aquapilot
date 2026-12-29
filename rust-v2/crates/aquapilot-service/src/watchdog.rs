//! Queue watchdog: detects a worker that stopped updating a running experiment.
//!
//! It does not kill or restart work. It makes the condition visible in `/api/health`
//! and keeps a last-check timestamp so an external supervisor can act.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

use crate::store::Store;

#[derive(Clone)]
pub struct Watchdog {
    store: Store,
    status: Arc<Mutex<Value>>,
    stale_after_seconds: u64,
}

impl Watchdog {
    pub fn new(store: Store) -> Self {
        let stale_after_seconds = std::env::var("AQUAPILOT_WATCHDOG_STALE_SECONDS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(300);
        Self {
            store,
            status: Arc::new(Mutex::new(json!({
                "healthy": null,
                "checked_at": null,
                "stale_after_seconds": stale_after_seconds,
                "warning": "watchdog has not run yet"
            }))),
            stale_after_seconds,
        }
    }

    pub fn check(&self) {
        let next = match self.store.oldest_running_age_seconds() {
            Ok(Some(age)) if age > self.stale_after_seconds => json!({
                "healthy": false,
                "checked_at": now_seconds(),
                "stale_after_seconds": self.stale_after_seconds,
                "oldest_running_seconds": age,
                "warning": format!("a running experiment has not updated its checkpoint for {age} s"),
            }),
            Ok(oldest) => json!({
                "healthy": true,
                "checked_at": now_seconds(),
                "stale_after_seconds": self.stale_after_seconds,
                "oldest_running_seconds": oldest,
            }),
            Err(error) => json!({
                "healthy": false,
                "checked_at": now_seconds(),
                "stale_after_seconds": self.stale_after_seconds,
                "warning": format!("queue watch failed: {error}"),
            }),
        };
        *self
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = next;
    }

    pub fn snapshot(&self) -> Value {
        self.status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn spawn(&self) {
        // Produce the first evidence synchronously before returning, so a
        // health probe right after startup does not race the new thread.
        self.check();
        let watchdog = self.clone();
        thread::Builder::new()
            .name("aquapilot-watchdog".to_owned())
            .spawn(move || loop {
                watchdog.check();
                thread::sleep(Duration::from_secs(5));
            })
            .expect("failed to spawn watchdog");
    }
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watchdog_with_stale_after(store: Store, stale_after_seconds: u64) -> Watchdog {
        Watchdog {
            store,
            status: Arc::new(Mutex::new(json!({"healthy": null}))),
            stale_after_seconds,
        }
    }

    #[test]
    fn healthy_snapshot_reports_empty_queue() {
        let store = Store::in_memory(2).expect("store");
        let watchdog = watchdog_with_stale_after(store, 300);
        watchdog.check();
        let snapshot = watchdog.snapshot();
        assert_eq!(snapshot["healthy"], true);
        assert_eq!(snapshot["stale_after_seconds"], 300);
        assert!(snapshot["checked_at"].as_u64().is_some());
        assert!(snapshot["oldest_running_seconds"].is_null());
    }

    #[test]
    fn stale_running_experiment_marks_watchdog_unhealthy() {
        let store = Store::in_memory(2).expect("store");
        store
            .create(
                "stale-run",
                "stale watchdog test",
                "asm1",
                "{}",
                None,
                "hash",
            )
            .expect("create");
        store.claim_next().expect("claim").expect("queued");
        let watchdog = watchdog_with_stale_after(store.clone(), 0);
        // started_at is second-granularity; wait until at least one second has
        // elapsed so the age is strictly greater than stale_after_seconds=0.
        std::thread::sleep(Duration::from_millis(1100));
        watchdog.check();
        let snapshot = watchdog.snapshot();
        assert_eq!(snapshot["healthy"], false, "{snapshot}");
        assert!(
            snapshot["warning"]
                .as_str()
                .expect("warning")
                .contains("has not updated its checkpoint"),
            "{snapshot}"
        );
        assert!(snapshot["oldest_running_seconds"].as_u64().unwrap_or(0) >= 1);
    }

    #[test]
    fn touch_running_refreshes_stale_watchdog_evidence() {
        let store = Store::in_memory(2).expect("store");
        store
            .create(
                "heartbeat-run",
                "heartbeat watchdog test",
                "asm1",
                "{}",
                None,
                "hash",
            )
            .expect("create");
        store.claim_next().expect("claim").expect("queued");
        let watchdog = watchdog_with_stale_after(store.clone(), 0);
        std::thread::sleep(Duration::from_millis(1100));
        watchdog.check();
        assert_eq!(watchdog.snapshot()["healthy"], false);
        store.touch_running("heartbeat-run").expect("touch");
        watchdog.check();
        assert_eq!(
            watchdog.snapshot()["healthy"],
            true,
            "{}",
            watchdog.snapshot()
        );
    }
}
