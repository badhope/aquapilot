//! First-class AquaPilot V2 Prometheus metrics.
//!
//! The metric names are stable operational identifiers. When a store counter
//! cannot be read the exporter emits `NaN` (and `aquapilot_store_healthy 0`)
//! rather than pretending the queue is empty.

use crate::store::Store;

fn escape_label(value: &str) -> String {
    value
        .replace('\\', r"\\")
        .replace('"', r#"\""#)
        .replace('\n', r"\n")
}

/// Render the V2 metrics in Prometheus text exposition format (0.0.4).
pub fn prometheus_text(store: &Store, version: &str, uptime_seconds: u64) -> String {
    let active = store.active_count().ok();
    let studies = store.study_count().ok();
    let store_healthy = active.is_some() && studies.is_some();
    let active_text = active.map_or_else(|| "NaN".to_owned(), |value| value.to_string());
    let studies_text = studies.map_or_else(|| "NaN".to_owned(), |value| value.to_string());
    let version = escape_label(version);
    format!(
        "# HELP aquapilot_info AquaPilot V2 build information
# TYPE aquapilot_info gauge
aquapilot_info{{version=\"{version}\"}} 1
# HELP aquapilot_queue_active Queued or running experiments (NaN when unreadable)
# TYPE aquapilot_queue_active gauge
aquapilot_queue_active {active_text}
# HELP aquapilot_queue_capacity Configured experiment queue capacity
# TYPE aquapilot_queue_capacity gauge
aquapilot_queue_capacity {}
# HELP aquapilot_studies Number of durable studies (NaN when unreadable)
# TYPE aquapilot_studies gauge
aquapilot_studies {studies_text}
# HELP aquapilot_uptime_seconds Process uptime
# TYPE aquapilot_uptime_seconds counter
aquapilot_uptime_seconds {uptime_seconds}
# HELP aquapilot_store_healthy Whether queue/store counters were read successfully
# TYPE aquapilot_store_healthy gauge
aquapilot_store_healthy {}
# NOTE per-route HTTP counters are not exposed by the V2 service; scrape the process supervisor for transport metrics.
",
        store.capacity(),
        if store_healthy { 1 } else { 0 }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_are_truthful_for_readable_counts() {
        let store = Store::in_memory(2).expect("store");
        store
            .create("exp-1", "run-1", "asm1", "{}", None, "hash")
            .expect("create");
        let text = prometheus_text(&store, "0.2.67", 5);
        assert!(text.contains("aquapilot_queue_active 1"), "{text}");
        assert!(text.contains("aquapilot_studies 0"), "{text}");
        assert!(text.contains("aquapilot_store_healthy 1"), "{text}");
        assert!(
            text.contains("aquapilot_info{version=\"0.2.67\"} 1"),
            "{text}"
        );
        assert!(!text.contains("legacy-read-projection"), "{text}");
        assert!(!text.contains("aquapilot_queue_active NaN"), "{text}");
    }
}
