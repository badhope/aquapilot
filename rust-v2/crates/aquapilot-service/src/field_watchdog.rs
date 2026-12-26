//! Independent field dead-man watchdog (v0.2.1).
//!
//! The AI field loop arms a persisted heartbeat before guarded automatic
//! writes and touches it each cycle. A separate thread watches that heartbeat:
//! if the process hangs or dies mid-cycle and the heartbeat becomes stale past
//! its timeout, the watchdog latches a persisted emergency stop and appends an
//! audit record. It never writes setpoints itself; it only removes permission
//! to write automatically until an operator clears the emergency stop.

use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

use crate::store::Store;

pub const DEFAULT_DEADMAN_TIMEOUT_SECONDS: i64 = 600;

pub fn deadman_timeout_seconds() -> i64 {
    std::env::var("AQUAPILOT_FIELD_DEADMAN_SECONDS")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .map(|value| value.clamp(2, 86_400))
        .unwrap_or(DEFAULT_DEADMAN_TIMEOUT_SECONDS)
}

pub fn poll_interval_seconds() -> u64 {
    std::env::var("AQUAPILOT_FIELD_WATCHDOG_POLL_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(|value| value.clamp(1, 60))
        .unwrap_or(5)
}

#[derive(Clone)]
pub struct FieldDeadmanWatchdog {
    store: Store,
}

impl FieldDeadmanWatchdog {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Check the persisted heartbeat at an explicit wall-clock second. Returns
    /// an evidence object only when this check changed state (latched an
    /// emergency stop or disarmed a stale non-auto heartbeat).
    pub fn check_at(&self, now: i64) -> Option<Value> {
        let heartbeat = match self.store.field_heartbeat() {
            Ok(value) => value,
            Err(error) => {
                tracing::warn!(%error, "field dead-man heartbeat read failed");
                return None;
            }
        };
        if !heartbeat.armed {
            return None;
        }
        let timeout = heartbeat.timeout_seconds.max(1);
        let age = now.saturating_sub(heartbeat.last_beat_at);
        if heartbeat.last_beat_at > 0 && age <= timeout {
            return None;
        }
        let state = self.store.field_state().unwrap_or_default();
        let cycle_id = heartbeat.decision_cycle_id.clone();
        if state.emergency_stop {
            let _ = self.store.disarm_field_heartbeat(&cycle_id, now);
            return Some(json!({
                "action": "already_emergency_stop",
                "decision_cycle_id": cycle_id,
                "age_seconds": age,
                "timeout_seconds": timeout,
            }));
        }
        if state.policy != "auto_with_guardrails" {
            let _ = self.store.disarm_field_heartbeat(&cycle_id, now);
            return Some(json!({
                "action": "disarmed_policy_not_auto",
                "decision_cycle_id": cycle_id,
                "policy": state.policy,
                "age_seconds": age,
                "timeout_seconds": timeout,
            }));
        }
        let reason = format!(
            "deadman_watchdog_stale_heartbeat; dc={cycle_id} age_seconds={age} timeout_seconds={timeout} last_beat_at={} policy={} action=emergency_stop_latched",
            heartbeat.last_beat_at, state.policy
        );
        if let Err(error) =
            self.store
                .update_field_state(true, &state.policy, "field-watchdog", &reason)
        {
            tracing::error!(%error, "field dead-man failed to latch emergency stop");
            return None;
        }
        let audit_seq = self
            .store
            .append_audit(
                "field.emergency_stop",
                "field-watchdog",
                "field-safety",
                Some(0.0),
                Some(1.0),
                &reason,
            )
            .ok()
            .map(|record| record.seq);
        let _ = self.store.disarm_field_heartbeat(&cycle_id, now);
        tracing::warn!(%cycle_id, age, timeout, "field dead-man watchdog latched emergency stop");
        Some(json!({
            "action": "emergency_stop_latched",
            "decision_cycle_id": cycle_id,
            "age_seconds": age,
            "timeout_seconds": timeout,
            "audit_seq": audit_seq,
            "reason": reason,
        }))
    }

    pub fn check_now(&self) -> Option<Value> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or_default();
        self.check_at(now)
    }

    pub fn spawn(&self) {
        self.spawn_with_interval(Duration::from_secs(poll_interval_seconds()));
    }

    /// Spawn the real independent watchdog thread with an explicit poll
    /// interval. Production uses `spawn()` (env-configured seconds); tests use
    /// this to exercise the real wall-clock timer path without sleeping 5 s.
    pub fn spawn_with_interval(&self, interval: Duration) {
        // Check synchronously first so a stale heartbeat from a crashed
        // previous process is latched before serving requests.
        let _ = self.check_now();
        let watchdog = self.clone();
        let interval = interval.max(Duration::from_millis(20));
        let _ = thread::Builder::new()
            .name("aquapilot-field-deadman".to_owned())
            .spawn(move || loop {
                thread::sleep(interval);
                let _ = watchdog.check_now();
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::FieldExecutionPolicy;

    #[test]
    fn stale_armed_heartbeat_latches_emergency_stop_and_audits() {
        let store = Store::in_memory(4).expect("store");
        store
            .update_field_state(
                false,
                FieldExecutionPolicy::AutoWithGuardrails.as_str(),
                "test",
                "auto",
            )
            .expect("policy");
        store
            .arm_field_heartbeat("dc-stale", 10, 1_000)
            .expect("arm");
        let watchdog = FieldDeadmanWatchdog::new(store.clone());
        assert!(
            watchdog.check_at(1_009).is_none(),
            "fresh heartbeat must not trip"
        );
        let evidence = watchdog.check_at(1_011).expect("stale heartbeat must trip");
        assert_eq!(evidence["action"], "emergency_stop_latched");
        assert_eq!(evidence["decision_cycle_id"], "dc-stale");
        let state = store.field_state().expect("state");
        assert!(state.emergency_stop);
        assert!(state.reason.contains("deadman_watchdog_stale_heartbeat"));
        assert!(state.reason.contains("dc-stale"));
        assert!(!store.field_heartbeat().expect("heartbeat").armed);
        let audits = store.list_audit(10).expect("audit");
        assert!(audits
            .iter()
            .any(|record| record.action == "field.emergency_stop"
                && record.actor == "field-watchdog"));
        // Latches only once; secondary checks do nothing.
        assert!(watchdog.check_at(1_020).is_none());
    }

    #[test]
    fn fresh_heartbeat_disarm_and_non_auto_policy_do_not_latch() {
        let store = Store::in_memory(4).expect("store");
        store
            .update_field_state(
                false,
                FieldExecutionPolicy::AutoWithGuardrails.as_str(),
                "test",
                "auto",
            )
            .expect("policy");
        store
            .arm_field_heartbeat("dc-fresh", 10, 2_000)
            .expect("arm");
        assert!(store.touch_field_heartbeat(2_008).expect("touch"));
        let watchdog = FieldDeadmanWatchdog::new(store.clone());
        assert!(watchdog.check_at(2_015).is_none());
        store
            .disarm_field_heartbeat("dc-fresh", 2_016)
            .expect("disarm");
        assert!(watchdog.check_at(2_100).is_none());
        assert!(!store.field_state().expect("state").emergency_stop);

        // Stale armed heartbeat with a non-auto persisted policy is disarmed
        // without latching an emergency stop.
        store
            .update_field_state(
                false,
                FieldExecutionPolicy::Simulation.as_str(),
                "test",
                "simulation",
            )
            .expect("policy");
        store.arm_field_heartbeat("dc-sim", 10, 3_000).expect("arm");
        let evidence = watchdog.check_at(3_020).expect("disarm evidence");
        assert_eq!(evidence["action"], "disarmed_policy_not_auto");
        let state = store.field_state().expect("state");
        assert!(!state.emergency_stop);
        assert!(!store.field_heartbeat().expect("heartbeat").armed);
    }

    #[test]
    fn real_background_thread_latches_stale_heartbeat_timer() {
        let store = Store::in_memory(4).expect("store");
        store
            .update_field_state(
                false,
                FieldExecutionPolicy::AutoWithGuardrails.as_str(),
                "test",
                "auto",
            )
            .expect("policy");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or_default();
        // 1 s timeout seeded at current wall clock; no further heartbeat touches
        // (simulates the AI loop arming then hanging forever).
        store
            .arm_field_heartbeat("dc-thread-hang", 1, now)
            .expect("arm");
        let watchdog = FieldDeadmanWatchdog::new(store.clone());
        watchdog.spawn_with_interval(Duration::from_millis(80));
        let mut latched = false;
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            if store.field_state().expect("state").emergency_stop {
                latched = true;
                break;
            }
        }
        assert!(
            latched,
            "real watchdog thread must latch emergency stop after 1 s timeout"
        );
        let state = store.field_state().expect("state");
        assert!(state.reason.contains("deadman_watchdog_stale_heartbeat"));
        assert!(state.reason.contains("dc-thread-hang"));
        let audit = store.list_audit(10).expect("audit");
        assert!(audit
            .iter()
            .any(|record| record.action == "field.emergency_stop"
                && record.actor == "field-watchdog"));
        assert!(!store.field_heartbeat().expect("heartbeat").armed);
    }
}
