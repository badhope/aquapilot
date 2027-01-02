//! B6-I5: alarm–asset–control interlock. Maps a measurement on an asset to
//! alarm/trip states with hysteresis, latches emergency shutdown trips until
//! an explicit reset when the process is back in a safe band, and emits
//! maintenance work-order records.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InterlockState {
    Normal,
    Alarm,
    Tripped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkOrder {
    pub asset_id: String,
    pub reason: String,
    pub step: u64,
    pub priority: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interlock {
    pub asset_id: String,
    pub alarm_level: f64,
    pub trip_level: f64,
    pub reset_margin: f64,
    pub state: InterlockState,
    pub latched: bool,
    pub history: Vec<(u64, InterlockState, String)>,
    pub work_orders: Vec<WorkOrder>,
}

impl Interlock {
    pub fn new(
        asset_id: impl Into<String>,
        alarm_level: f64,
        trip_level: f64,
        reset_margin: f64,
    ) -> Result<Self, String> {
        if !alarm_level.is_finite()
            || !trip_level.is_finite()
            || !reset_margin.is_finite()
            || reset_margin < 0.0
            || trip_level <= alarm_level
        {
            return Err("interlock requires finite trip > alarm and reset_margin >= 0".to_owned());
        }
        Ok(Self {
            asset_id: asset_id.into(),
            alarm_level,
            trip_level,
            reset_margin,
            state: InterlockState::Normal,
            latched: false,
            history: Vec::new(),
            work_orders: Vec::new(),
        })
    }

    fn set(&mut self, step: u64, state: InterlockState, reason: &str) {
        if self.state != state {
            self.state = state;
            self.history.push((step, state, reason.to_owned()));
        }
    }

    /// Evaluate a reading. Crossing `trip_level` latches a shutdown trip and
    /// opens a high-priority work order once per trip; crossing `alarm_level`
    /// raises an alarm. Falling below `alarm_level - reset_margin` returns to
    /// normal only when not latched.
    pub fn update(&mut self, step: u64, value: f64) -> Result<InterlockState, String> {
        if !value.is_finite() {
            return Err("measurement must be finite".to_owned());
        }
        if value >= self.trip_level {
            if !self.latched {
                self.latched = true;
                self.work_orders.push(WorkOrder {
                    asset_id: self.asset_id.clone(),
                    reason: format!("trip at {value:.3} >= {:.3}", self.trip_level),
                    step,
                    priority: "high".to_owned(),
                });
            }
            self.set(step, InterlockState::Tripped, "trip threshold reached");
        } else if value >= self.alarm_level {
            if !self.latched {
                self.set(step, InterlockState::Alarm, "alarm threshold reached");
            }
        } else if value < self.alarm_level - self.reset_margin && !self.latched {
            self.set(step, InterlockState::Normal, "returned below reset band");
        }
        Ok(self.state)
    }

    /// Explicit operator reset of a latched trip; only allowed when the last
    /// reading is below the alarm reset band and `force` is false.
    pub fn reset_trip(&mut self, step: u64, value: f64) -> Result<bool, String> {
        if !value.is_finite() {
            return Err("measurement must be finite".to_owned());
        }
        if !self.latched {
            return Ok(false);
        }
        if value >= self.alarm_level - self.reset_margin {
            return Err("cannot reset trip while process is above the reset band".to_owned());
        }
        self.latched = false;
        self.set(step, InterlockState::Normal, "operator reset");
        Ok(true)
    }

    pub fn esd_tripped(&self) -> bool {
        self.latched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interlock_trips_latches_and_requires_safe_reset() {
        let mut il = Interlock::new("pump-1", 80.0, 100.0, 5.0).expect("interlock");
        assert!(Interlock::new("bad", 100.0, 80.0, 5.0).is_err());
        assert_eq!(il.update(1, 50.0).unwrap(), InterlockState::Normal);
        assert_eq!(il.update(2, 85.0).unwrap(), InterlockState::Alarm);
        assert_eq!(il.update(3, 107.0).unwrap(), InterlockState::Tripped);
        assert!(il.esd_tripped());
        assert_eq!(il.work_orders.len(), 1);
        assert_eq!(il.update(4, 110.0).unwrap(), InterlockState::Tripped);
        assert_eq!(il.work_orders.len(), 1);
        assert!(il.reset_trip(5, 90.0).is_err());
        assert!(il.reset_trip(6, 70.0).unwrap());
        assert!(!il.esd_tripped());
        assert_eq!(il.state, InterlockState::Normal);
        assert!(!il.reset_trip(7, 70.0).unwrap());
        assert!(il.update(8, f64::NAN).is_err());
    }
}
