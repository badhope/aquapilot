//! B6-I1: industrial alarm state machine (active / acknowledged / cleared)
//! with suppression windows and an auditable transition log.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlarmState {
    Active,
    Acknowledged,
    Cleared,
    Suppressed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlarmEvent {
    pub at_step: u64,
    pub state: AlarmState,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alarm {
    pub id: String,
    pub state: AlarmState,
    pub suppressed_until: Option<u64>,
    pub history: Vec<AlarmEvent>,
}

impl Alarm {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            state: AlarmState::Cleared,
            suppressed_until: None,
            history: Vec::new(),
        }
    }

    fn transition(&mut self, at_step: u64, state: AlarmState, reason: &str) {
        self.state = state;
        self.history.push(AlarmEvent {
            at_step,
            state,
            reason: reason.to_owned(),
        });
    }

    /// A new alarm condition. Ignored while suppressed (until expired) or
    /// already active/acknowledged (keeps existing state and history).
    pub fn raise(&mut self, at_step: u64) -> bool {
        if let Some(until) = self.suppressed_until {
            if at_step < until {
                return false;
            }
            self.suppressed_until = None;
        }
        match self.state {
            AlarmState::Active | AlarmState::Acknowledged => false,
            AlarmState::Cleared | AlarmState::Suppressed => {
                self.transition(at_step, AlarmState::Active, "raised");
                true
            }
        }
    }

    /// Operator acknowledgement; only active alarms can be acknowledged.
    pub fn acknowledge(&mut self, at_step: u64) -> bool {
        if self.state == AlarmState::Active {
            self.transition(at_step, AlarmState::Acknowledged, "acknowledged");
            true
        } else {
            false
        }
    }

    /// Clear on return-to-normal; clears both active and acknowledged alarms.
    pub fn clear(&mut self, at_step: u64) -> bool {
        match self.state {
            AlarmState::Active | AlarmState::Acknowledged => {
                self.transition(at_step, AlarmState::Cleared, "cleared");
                true
            }
            _ => false,
        }
    }

    /// Suppress alarms until `until_step` (exclusive); an active alarm clears.
    pub fn suppress(&mut self, at_step: u64, until_step: u64) -> Result<(), String> {
        if until_step <= at_step {
            return Err("suppression must extend beyond the current step".to_owned());
        }
        self.suppressed_until = Some(until_step);
        if matches!(self.state, AlarmState::Active | AlarmState::Acknowledged) {
            self.transition(at_step, AlarmState::Suppressed, "suppressed");
        }
        Ok(())
    }

    /// Whether the alarm should be shown as an unacknowledged active alarm.
    pub fn is_unacknowledged(&self) -> bool {
        self.state == AlarmState::Active
    }
}

/// Deterministic replay of a binary condition series through one alarm.
pub fn replay_conditions(
    alarm: &mut Alarm,
    conditions: &[bool],
    acknowledgements: &[bool],
) -> Result<usize, String> {
    if conditions.len() != acknowledgements.len() {
        return Err("conditions and acknowledgements must align".to_owned());
    }
    let mut raised_events = 0usize;
    for (step, (&active, &ack)) in conditions.iter().zip(acknowledgements).enumerate() {
        let step = step as u64;
        if active {
            if alarm.raise(step) {
                raised_events += 1;
            }
            if ack {
                alarm.acknowledge(step);
            }
        } else {
            alarm.clear(step);
        }
    }
    Ok(raised_events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alarm_state_machine_handles_ack_clear_and_suppress() {
        let mut a = Alarm::new("high_level");
        assert!(a.raise(1));
        assert!(!a.raise(2));
        assert!(a.is_unacknowledged());
        assert!(a.acknowledge(3));
        assert!(!a.acknowledge(4));
        assert!(a.clear(5));
        assert!(!a.clear(6));
        assert_eq!(a.state, AlarmState::Cleared);

        a.suppress(7, 20).expect("suppress");
        assert!(!a.raise(10));
        assert!(a.raise(20));
        assert!(a.suppress(21, 21).is_err());
        let states: Vec<AlarmState> = a.history.iter().map(|e| e.state).collect();
        assert_eq!(
            states,
            vec![
                AlarmState::Active,
                AlarmState::Acknowledged,
                AlarmState::Cleared,
                AlarmState::Active
            ]
        );
    }

    #[test]
    fn replay_counts_raised_events_and_requires_aligned_inputs() {
        let mut a = Alarm::new("x");
        let count = replay_conditions(
            &mut a,
            &[false, true, true, false, true, false],
            &[false, false, true, false, false, false],
        )
        .expect("replay");
        assert_eq!(count, 2);
        assert_eq!(a.state, AlarmState::Cleared);
        assert!(replay_conditions(&mut a, &[true], &[]).is_err());
    }
}
