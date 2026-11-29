use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::sync::Mutex;

/// Circuit breaker state for a single downstream authority channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CircuitState {
    Closed {
        consecutive_failures: u32,
    },
    Open {
        opened_at: DateTime<Utc>,
        reopen_at: DateTime<Utc>,
    },
    HalfOpen {
        probe_in_flight: bool,
    },
}

/// Per-authority circuit breaker registry to prevent hammering failing SMTP/authority endpoints.
#[derive(Debug)]
pub struct CircuitBreakerRegistry {
    failure_threshold: u32,
    cooldown: Duration,
    states: Mutex<HashMap<String, CircuitState>>,
}

impl CircuitBreakerRegistry {
    /// Creates a new registry with the given consecutive failure threshold and open cooldown.
    pub fn new(failure_threshold: u32, cooldown_secs: u64) -> Self {
        Self {
            failure_threshold: failure_threshold.max(1),
            cooldown: Duration::seconds(cooldown_secs.max(1) as i64),
            states: Mutex::new(HashMap::new()),
        }
    }

    /// Returns `true` if a request to `key` is permitted at `now`.
    /// Transitions an expired `Open` circuit to `HalfOpen` and allows a single probe.
    pub fn allow_request(&self, key: &str, now: DateTime<Utc>) -> bool {
        let mut guard = self.states.lock().expect("circuit breaker mutex poisoned");
        let entry = guard
            .entry(key.to_string())
            .or_insert(CircuitState::Closed {
                consecutive_failures: 0,
            });

        match entry {
            CircuitState::Closed { .. } => true,
            CircuitState::Open { reopen_at, .. } => {
                if now >= *reopen_at {
                    *entry = CircuitState::HalfOpen {
                        probe_in_flight: true,
                    };
                    true
                } else {
                    false
                }
            }
            CircuitState::HalfOpen { probe_in_flight } => {
                if *probe_in_flight {
                    false
                } else {
                    *probe_in_flight = true;
                    true
                }
            }
        }
    }

    /// Records a successful delivery and resets the circuit to `Closed`.
    pub fn record_success(&self, key: &str) {
        let mut guard = self.states.lock().expect("circuit breaker mutex poisoned");
        guard.insert(
            key.to_string(),
            CircuitState::Closed {
                consecutive_failures: 0,
            },
        );
    }

    /// Records a failed delivery. Opens the circuit once `failure_threshold` is reached
    /// or immediately if a `HalfOpen` probe fails.
    pub fn record_failure(&self, key: &str, now: DateTime<Utc>) {
        let mut guard = self.states.lock().expect("circuit breaker mutex poisoned");
        let entry = guard
            .entry(key.to_string())
            .or_insert(CircuitState::Closed {
                consecutive_failures: 0,
            });

        match entry {
            CircuitState::Closed {
                consecutive_failures,
            } => {
                *consecutive_failures += 1;
                if *consecutive_failures >= self.failure_threshold {
                    *entry = CircuitState::Open {
                        opened_at: now,
                        reopen_at: now + self.cooldown,
                    };
                }
            }
            CircuitState::Open { .. } => {
                *entry = CircuitState::Open {
                    opened_at: now,
                    reopen_at: now + self.cooldown,
                };
            }
            CircuitState::HalfOpen { .. } => {
                *entry = CircuitState::Open {
                    opened_at: now,
                    reopen_at: now + self.cooldown,
                };
            }
        }
    }

    /// Returns the current circuit state for `key`, if any.
    pub fn state_of(&self, key: &str) -> CircuitState {
        let guard = self.states.lock().expect("circuit breaker mutex poisoned");
        guard.get(key).cloned().unwrap_or(CircuitState::Closed {
            consecutive_failures: 0,
        })
    }
}
