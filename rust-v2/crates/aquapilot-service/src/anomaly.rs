//! B6-I4: pointwise and event-based anomaly detection metrics for SWaT/WADI
//! style time-series benchmarks, including detection delay in samples.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DetectionMetrics {
    pub tp: usize,
    pub fp: usize,
    pub tn: usize,
    pub fn_count: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    pub mean_detection_delay_steps: Option<f64>,
}

/// Pointwise confusion metrics. `labels[i] != 0` means anomaly, `pred[i] != 0`
/// means alarm. Zero-division cases report 0.0 instead of NaN.
pub fn evaluate_pointwise(labels: &[u8], pred: &[u8]) -> Result<DetectionMetrics, String> {
    if labels.is_empty() || labels.len() != pred.len() {
        return Err("labels and predictions must be non-empty and equally long".to_owned());
    }
    let (mut tp, mut fp, mut tn, mut fn_count) = (0usize, 0usize, 0usize, 0usize);
    for (y, p) in labels.iter().zip(pred) {
        match (*y != 0, *p != 0) {
            (true, true) => tp += 1,
            (false, true) => fp += 1,
            (false, false) => tn += 1,
            (true, false) => fn_count += 1,
        }
    }
    let precision = ratio(tp, tp + fp);
    let recall = ratio(tp, tp + fn_count);
    let f1 = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    Ok(DetectionMetrics {
        tp,
        fp,
        tn,
        fn_count,
        precision,
        recall,
        f1,
        mean_detection_delay_steps: None,
    })
}

fn ratio(num: usize, den: usize) -> f64 {
    if den == 0 {
        0.0
    } else {
        num as f64 / den as f64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EventMetrics {
    pub events: usize,
    pub detected_events: usize,
    pub false_alarm_events: usize,
    pub event_recall: f64,
    pub mean_detection_delay_steps: Option<f64>,
}

/// Event-based evaluation: each contiguous anomaly run in `labels` counts as
/// one event, detected if an alarm occurs within `[event_start, event_end +
/// grace_steps]`; the delay is the first alarm index minus event start.
/// Alarms outside any event's grace window form false alarm events.
pub fn evaluate_events(
    labels: &[u8],
    pred: &[u8],
    grace_steps: usize,
) -> Result<EventMetrics, String> {
    if labels.is_empty() || labels.len() != pred.len() {
        return Err("labels and predictions must be non-empty and equally long".to_owned());
    }
    let mut events = Vec::<(usize, usize)>::new();
    let mut i = 0;
    while i < labels.len() {
        if labels[i] != 0 {
            let start = i;
            while i < labels.len() && labels[i] != 0 {
                i += 1;
            }
            events.push((start, i - 1));
        } else {
            i += 1;
        }
    }
    let mut detected = 0usize;
    let mut delays = Vec::new();
    let mut covered = vec![false; pred.len()];
    for &(start, end) in &events {
        let window_end = (end + grace_steps).min(pred.len() - 1);
        let mut first_alarm = None;
        for idx in start..=window_end {
            if pred[idx] != 0 {
                first_alarm = Some(idx);
                break;
            }
        }
        if let Some(idx) = first_alarm {
            detected += 1;
            delays.push((idx - start) as f64);
            for item in covered.iter_mut().take(window_end + 1).skip(start) {
                *item = true;
            }
        }
    }
    // False alarm events: contiguous alarm runs whose samples are all outside
    // any detected event window.
    let mut false_alarm_events = 0usize;
    let mut j = 0;
    while j < pred.len() {
        if pred[j] != 0 {
            let mut any_uncovered = false;
            while j < pred.len() && pred[j] != 0 {
                if !covered[j] {
                    any_uncovered = true;
                }
                j += 1;
            }
            if any_uncovered {
                false_alarm_events += 1;
            }
        } else {
            j += 1;
        }
    }
    let mean_detection_delay_steps = if delays.is_empty() {
        None
    } else {
        Some(delays.iter().sum::<f64>() / delays.len() as f64)
    };
    Ok(EventMetrics {
        events: events.len(),
        detected_events: detected,
        false_alarm_events,
        event_recall: ratio(detected, events.len()),
        mean_detection_delay_steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointwise_metrics_handle_perfect_and_empty_cases() {
        let m = evaluate_pointwise(&[0, 1, 1, 0], &[0, 1, 0, 1]).expect("metrics");
        assert_eq!((m.tp, m.fp, m.tn, m.fn_count), (1, 1, 1, 1));
        assert!((m.precision - 0.5).abs() < 1e-9);
        assert!((m.recall - 0.5).abs() < 1e-9);
        assert!((m.f1 - 0.5).abs() < 1e-9);
        let all_negative = evaluate_pointwise(&[0, 0], &[0, 0]).expect("metrics");
        assert_eq!(all_negative.f1, 0.0);
        assert!(evaluate_pointwise(&[], &[]).is_err());
        assert!(evaluate_pointwise(&[0, 1], &[0]).is_err());
    }

    #[test]
    fn event_metrics_report_delay_and_false_alarm_events() {
        let labels = [0, 1, 1, 0, 0, 1, 0, 0, 0];
        let pred = [0, 0, 1, 0, 1, 0, 0, 1, 0];
        let m = evaluate_events(&labels, &pred, 1).expect("events");
        assert_eq!(m.events, 2);
        // Event 1 (1..=2) alarmed at 2 (delay 1); event 2 (5) missed.
        assert_eq!(m.detected_events, 1);
        assert_eq!(m.event_recall, 0.5);
        assert_eq!(m.mean_detection_delay_steps, Some(1.0));
        // Alarm at 4 and 7 are outside any event window -> 2 false alarm events.
        assert_eq!(m.false_alarm_events, 2);
        assert!(evaluate_events(&labels, &pred[..3], 1).is_err());
    }
}
