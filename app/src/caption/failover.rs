//! Cloud <-> Local STT failover state machine with hysteresis to prevent flapping.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ActiveEngine {
    #[default]
    Cloud,
    Local,
    Standby,
}

impl ActiveEngine {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cloud => "Cloud WS",
            Self::Local => "Local Sidecar",
            Self::Standby => "Standby",
        }
    }
}

pub struct FailoverStateMachine {
    pub active: ActiveEngine,
    cloud_failures: u32,
    cloud_healthy_since: Option<Instant>,
    pub fail_threshold: u32,
    pub recovery_hold: Duration,
}

impl Default for FailoverStateMachine {
    fn default() -> Self {
        Self {
            active: ActiveEngine::Standby,
            cloud_failures: 0,
            cloud_healthy_since: None,
            fail_threshold: 2,
            recovery_hold: Duration::from_secs(8),
        }
    }
}

impl FailoverStateMachine {
    pub fn on_cloud_healthy(&mut self, now: Instant) -> bool {
        self.cloud_failures = 0;
        let since = *self.cloud_healthy_since.get_or_insert(now);
        if self.active != ActiveEngine::Cloud && now.duration_since(since) >= self.recovery_hold {
            self.active = ActiveEngine::Cloud;
            return true;
        }
        if self.active == ActiveEngine::Standby {
            self.active = ActiveEngine::Cloud;
            return true;
        }
        false
    }

    pub fn on_cloud_error(&mut self, local_ready: bool) -> bool {
        self.cloud_healthy_since = None;
        self.cloud_failures = self.cloud_failures.saturating_add(1);
        if self.cloud_failures >= self.fail_threshold {
            let target = if local_ready {
                ActiveEngine::Local
            } else {
                ActiveEngine::Standby
            };
            if self.active != target {
                self.active = target;
                return true;
            }
        }
        false
    }

    pub fn force_local(&mut self, local_ready: bool) {
        self.cloud_failures = 0;
        self.cloud_healthy_since = None;
        self.active = if local_ready {
            ActiveEngine::Local
        } else {
            ActiveEngine::Standby
        };
    }

    pub fn reset(&mut self) {
        self.active = ActiveEngine::Standby;
        self.cloud_failures = 0;
        self.cloud_healthy_since = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fails_over_to_local_and_recovers_with_hysteresis() {
        let mut sm = FailoverStateMachine::default();
        let t0 = Instant::now();
        assert!(sm.on_cloud_healthy(t0));
        assert_eq!(sm.active, ActiveEngine::Cloud);

        // Single transient error should not flip immediately.
        assert!(!sm.on_cloud_error(true));
        assert_eq!(sm.active, ActiveEngine::Cloud);

        // Second error triggers failover to Local.
        assert!(sm.on_cloud_error(true));
        assert_eq!(sm.active, ActiveEngine::Local);

        // Early healthy signal should stay on Local until recovery_hold elapses.
        assert!(!sm.on_cloud_healthy(t0 + Duration::from_secs(2)));
        assert_eq!(sm.active, ActiveEngine::Local);

        // After 8+ seconds continuous health, returns to Cloud.
        assert!(sm.on_cloud_healthy(t0 + Duration::from_secs(11)));
        assert_eq!(sm.active, ActiveEngine::Cloud);
    }
}
