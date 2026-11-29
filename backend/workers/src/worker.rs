use chrono::{DateTime, Duration, Utc};
use civic1_integrations::CapabilityLevel;
use std::sync::Arc;
use tracing::{info, warn};

use crate::circuit_breaker::CircuitBreakerRegistry;
use crate::config::WorkerConfig;
use crate::email::{EmailTransport, OutboundEmail};
use crate::outbox::{OutboxError, OutboxItem, OutboxStore};
use crate::{next_backoff_seconds, MAX_SUBMISSION_RETRIES};

/// Summary of a single `OutboxWorker::run_once` drain cycle.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WorkerTickReport {
    pub claimed: usize,
    pub delivered: usize,
    pub retried: usize,
    pub deferred_circuit_open: usize,
    pub dead_lettered: usize,
}

/// Drains pending Level B outbox items to official email via `EmailTransport`
/// with bounded exponential backoff, per-authority circuit breaking, and dead-lettering.
pub struct OutboxWorker<S, T> {
    store: Arc<S>,
    transport: Arc<T>,
    circuit_breaker: Arc<CircuitBreakerRegistry>,
    config: WorkerConfig,
}

impl<S, T> OutboxWorker<S, T>
where
    S: OutboxStore,
    T: EmailTransport,
{
    pub fn new(store: Arc<S>, transport: Arc<T>, config: WorkerConfig) -> Self {
        let circuit_breaker = Arc::new(CircuitBreakerRegistry::new(
            config.circuit_failure_threshold,
            config.circuit_cooldown_secs,
        ));
        Self {
            store,
            transport,
            circuit_breaker,
            config,
        }
    }

    pub fn circuit_breaker(&self) -> &CircuitBreakerRegistry {
        &self.circuit_breaker
    }

    /// Claims up to `batch_size` due pending items and processes each one.
    pub async fn run_once(&self, now: DateTime<Utc>) -> Result<WorkerTickReport, OutboxError> {
        let items = self
            .store
            .claim_due_pending(now, self.config.batch_size)
            .await?;
        let mut report = WorkerTickReport {
            claimed: items.len(),
            ..Default::default()
        };

        for item in items {
            self.process_item(item, now, &mut report).await?;
        }

        Ok(report)
    }

    async fn process_item(
        &self,
        item: OutboxItem,
        now: DateTime<Utc>,
        report: &mut WorkerTickReport,
    ) -> Result<(), OutboxError> {
        if !self.circuit_breaker.allow_request(&item.authority_id, now) {
            let defer_until = now + Duration::seconds(self.config.circuit_cooldown_secs as i64);
            self.store
                .defer_circuit_open(
                    item.id,
                    defer_until,
                    format!("circuit open for authority {}", item.authority_id),
                )
                .await?;
            report.deferred_circuit_open += 1;
            return Ok(());
        }

        let outbound = match build_outbound_email(&item) {
            Ok(msg) => msg,
            Err(reason) => {
                warn!(
                    outbox_id = %item.id,
                    authority_id = %item.authority_id,
                    "dead-lettering invalid outbox item: {reason}"
                );
                self.store
                    .mark_dead_letter(item.id, item.retry_count, reason, now)
                    .await?;
                report.dead_lettered += 1;
                return Ok(());
            }
        };

        match self.transport.send_email(&outbound).await {
            Ok(()) => {
                self.circuit_breaker.record_success(&item.authority_id);
                self.store.mark_delivered(item.id, now).await?;
                info!(
                    outbox_id = %item.id,
                    authority_id = %item.authority_id,
                    "level_b outbox email delivered (unacknowledged)"
                );
                report.delivered += 1;
            }
            Err(err) => {
                self.circuit_breaker.record_failure(&item.authority_id, now);
                let next_retry_count = item.retry_count + 1;
                let effective_max = item
                    .max_attempts
                    .min(self.config.max_attempts)
                    .min(MAX_SUBMISSION_RETRIES);

                let detail = err.to_string();
                match next_backoff_seconds(item.retry_count) {
                    Some(wait_secs) if next_retry_count < effective_max => {
                        let next_retry_at = now + Duration::seconds(wait_secs as i64);
                        self.store
                            .mark_retry(item.id, next_retry_count, next_retry_at, detail, now)
                            .await?;
                        report.retried += 1;
                    }
                    _ => {
                        warn!(
                            outbox_id = %item.id,
                            authority_id = %item.authority_id,
                            retry_count = next_retry_count,
                            "outbox item exhausted retries, moving to dead_letter"
                        );
                        self.store
                            .mark_dead_letter(item.id, next_retry_count, detail, now)
                            .await?;
                        report.dead_lettered += 1;
                    }
                }
            }
        }

        Ok(())
    }
}

fn build_outbound_email(item: &OutboxItem) -> Result<OutboundEmail, String> {
    if item.capability_level != CapabilityLevel::B {
        return Err(format!(
            "unsupported capability level {:?} for email worker",
            item.capability_level
        ));
    }

    let to = item
        .recipient_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.contains('@'))
        .ok_or_else(|| "missing or invalid recipient_email".to_string())?
        .to_string();

    let subject = item
        .payload
        .get("subject")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "payload missing non-empty 'subject'".to_string())?
        .to_string();

    let body = item
        .payload
        .get("body_text")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "payload missing non-empty 'body_text'".to_string())?
        .to_string();

    Ok(OutboundEmail {
        to,
        subject,
        body,
        idempotency_key: item.idempotency_key.clone(),
    })
}
