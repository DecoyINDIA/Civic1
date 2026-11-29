pub mod circuit_breaker;
pub mod config;
pub mod email;
pub mod outbox;
pub mod postgres_store;
pub mod worker;

pub use circuit_breaker::{CircuitBreakerRegistry, CircuitState};
pub use config::{ConfigError, SmtpConfig, WorkerConfig};
pub use email::{EmailError, EmailTransport, LettreSmtpTransport, OutboundEmail};
pub use outbox::{
    InMemoryOutboxStore, NewOutboxItem, OutboxError, OutboxItem, OutboxStatus, OutboxStore,
};
pub use postgres_store::PostgresOutboxStore;
pub use worker::{OutboxWorker, WorkerTickReport};

/// Bounded retry policy for PostgreSQL-backed transactional outbox workers.
pub const MAX_SUBMISSION_RETRIES: u32 = 5;

pub fn next_backoff_seconds(attempt: u32) -> Option<u64> {
    if attempt >= MAX_SUBMISSION_RETRIES {
        None
    } else {
        Some(30u64 * 2u64.pow(attempt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_is_bounded_and_exponential() {
        assert_eq!(next_backoff_seconds(0), Some(30));
        assert_eq!(next_backoff_seconds(1), Some(60));
        assert_eq!(next_backoff_seconds(4), Some(480));
        assert_eq!(next_backoff_seconds(5), None);
    }
}
