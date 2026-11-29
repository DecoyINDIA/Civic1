use async_trait::async_trait;
use chrono::{DateTime, Utc};
use civic1_integrations::CapabilityLevel;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::Mutex;
use thiserror::Error;
use uuid::Uuid;

use crate::MAX_SUBMISSION_RETRIES;

/// Lifecycle state of a transactional outbox item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxStatus {
    Pending,
    InFlight,
    Delivered,
    DeadLetter,
}

impl OutboxStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InFlight => "in_flight",
            Self::Delivered => "delivered",
            Self::DeadLetter => "dead_letter",
        }
    }
}

impl FromStr for OutboxStatus {
    type Err = OutboxError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(Self::Pending),
            "in_flight" => Ok(Self::InFlight),
            "delivered" => Ok(Self::Delivered),
            "dead_letter" => Ok(Self::DeadLetter),
            other => Err(OutboxError::InvalidState(format!(
                "unknown outbox status: {other}"
            ))),
        }
    }
}

/// Input to enqueue a new transactional outbox item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewOutboxItem {
    pub grievance_id: Uuid,
    pub authority_id: String,
    pub capability_level: CapabilityLevel,
    pub channel: String,
    pub idempotency_key: String,
    pub recipient_email: Option<String>,
    pub payload: serde_json::Value,
    pub max_attempts: Option<u32>,
    pub next_retry_at: Option<DateTime<Utc>>,
}

/// Persisted transactional outbox record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxItem {
    pub id: Uuid,
    pub grievance_id: Uuid,
    pub authority_id: String,
    pub capability_level: CapabilityLevel,
    pub channel: String,
    pub idempotency_key: String,
    pub recipient_email: Option<String>,
    pub payload: serde_json::Value,
    pub status: OutboxStatus,
    pub retry_count: u32,
    pub max_attempts: u32,
    pub next_retry_at: DateTime<Utc>,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub error_detail: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Errors from outbox storage or worker execution.
#[derive(Debug, Error)]
pub enum OutboxError {
    #[error("duplicate idempotency key: {0}")]
    DuplicateIdempotencyKey(String),
    #[error("outbox item not found: {0}")]
    NotFound(Uuid),
    #[error("invalid outbox state: {0}")]
    InvalidState(String),
    #[error("database error: {0}")]
    Database(String),
}

/// Storage abstraction for the transactional outbox.
#[async_trait]
pub trait OutboxStore: Send + Sync {
    async fn enqueue(&self, item: NewOutboxItem) -> Result<OutboxItem, OutboxError>;
    async fn claim_due_pending(
        &self,
        now: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<OutboxItem>, OutboxError>;
    async fn mark_delivered(
        &self,
        id: Uuid,
        delivered_at: DateTime<Utc>,
    ) -> Result<(), OutboxError>;
    async fn mark_retry(
        &self,
        id: Uuid,
        retry_count: u32,
        next_retry_at: DateTime<Utc>,
        error_detail: String,
        attempted_at: DateTime<Utc>,
    ) -> Result<(), OutboxError>;
    async fn defer_circuit_open(
        &self,
        id: Uuid,
        next_retry_at: DateTime<Utc>,
        error_detail: String,
    ) -> Result<(), OutboxError>;
    async fn mark_dead_letter(
        &self,
        id: Uuid,
        retry_count: u32,
        error_detail: String,
        attempted_at: DateTime<Utc>,
    ) -> Result<(), OutboxError>;
    async fn get(&self, id: Uuid) -> Result<Option<OutboxItem>, OutboxError>;
}

/// Thread-safe in-memory `OutboxStore` for unit, integration, and E2E tests.
#[derive(Debug, Default)]
pub struct InMemoryOutboxStore {
    inner: Mutex<InMemoryState>,
}

#[derive(Debug, Default)]
struct InMemoryState {
    items: HashMap<Uuid, OutboxItem>,
    idempotency_keys: HashSet<String>,
}

impl InMemoryOutboxStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list_all(&self) -> Vec<OutboxItem> {
        let guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        let mut items: Vec<_> = guard.items.values().cloned().collect();
        items.sort_by_key(|i| i.created_at);
        items
    }
}

#[async_trait]
impl OutboxStore for InMemoryOutboxStore {
    async fn enqueue(&self, item: NewOutboxItem) -> Result<OutboxItem, OutboxError> {
        let mut guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        if guard.idempotency_keys.contains(&item.idempotency_key) {
            return Err(OutboxError::DuplicateIdempotencyKey(item.idempotency_key));
        }
        guard.idempotency_keys.insert(item.idempotency_key.clone());

        let now = Utc::now();
        let max_attempts = item
            .max_attempts
            .unwrap_or(MAX_SUBMISSION_RETRIES)
            .clamp(1, MAX_SUBMISSION_RETRIES);

        let record = OutboxItem {
            id: Uuid::new_v4(),
            grievance_id: item.grievance_id,
            authority_id: item.authority_id,
            capability_level: item.capability_level,
            channel: item.channel,
            idempotency_key: item.idempotency_key,
            recipient_email: item.recipient_email,
            payload: item.payload,
            status: OutboxStatus::Pending,
            retry_count: 0,
            max_attempts,
            next_retry_at: item.next_retry_at.unwrap_or(now),
            last_attempt_at: None,
            delivered_at: None,
            error_detail: None,
            created_at: now,
            updated_at: now,
        };
        guard.items.insert(record.id, record.clone());
        Ok(record)
    }

    async fn claim_due_pending(
        &self,
        now: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<OutboxItem>, OutboxError> {
        let mut guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        let mut due_ids: Vec<(DateTime<Utc>, Uuid)> = guard
            .items
            .values()
            .filter(|i| i.status == OutboxStatus::Pending && i.next_retry_at <= now)
            .map(|i| (i.next_retry_at, i.id))
            .collect();
        due_ids.sort_by_key(|(t, id)| (*t, *id));
        due_ids.truncate(limit);

        let mut claimed = Vec::with_capacity(due_ids.len());
        for (_, id) in due_ids {
            if let Some(item) = guard.items.get_mut(&id) {
                item.status = OutboxStatus::InFlight;
                item.updated_at = now;
                claimed.push(item.clone());
            }
        }
        Ok(claimed)
    }

    async fn mark_delivered(
        &self,
        id: Uuid,
        delivered_at: DateTime<Utc>,
    ) -> Result<(), OutboxError> {
        let mut guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        let item = guard.items.get_mut(&id).ok_or(OutboxError::NotFound(id))?;
        item.status = OutboxStatus::Delivered;
        item.last_attempt_at = Some(delivered_at);
        item.delivered_at = Some(delivered_at);
        item.error_detail = None;
        item.updated_at = delivered_at;
        Ok(())
    }

    async fn mark_retry(
        &self,
        id: Uuid,
        retry_count: u32,
        next_retry_at: DateTime<Utc>,
        error_detail: String,
        attempted_at: DateTime<Utc>,
    ) -> Result<(), OutboxError> {
        let mut guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        let item = guard.items.get_mut(&id).ok_or(OutboxError::NotFound(id))?;
        item.status = OutboxStatus::Pending;
        item.retry_count = retry_count;
        item.next_retry_at = next_retry_at;
        item.last_attempt_at = Some(attempted_at);
        item.error_detail = Some(error_detail);
        item.updated_at = attempted_at;
        Ok(())
    }

    async fn defer_circuit_open(
        &self,
        id: Uuid,
        next_retry_at: DateTime<Utc>,
        error_detail: String,
    ) -> Result<(), OutboxError> {
        let mut guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        let item = guard.items.get_mut(&id).ok_or(OutboxError::NotFound(id))?;
        item.status = OutboxStatus::Pending;
        item.next_retry_at = next_retry_at;
        item.error_detail = Some(error_detail);
        item.updated_at = Utc::now();
        Ok(())
    }

    async fn mark_dead_letter(
        &self,
        id: Uuid,
        retry_count: u32,
        error_detail: String,
        attempted_at: DateTime<Utc>,
    ) -> Result<(), OutboxError> {
        let mut guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        let item = guard.items.get_mut(&id).ok_or(OutboxError::NotFound(id))?;
        item.status = OutboxStatus::DeadLetter;
        item.retry_count = retry_count;
        item.last_attempt_at = Some(attempted_at);
        item.error_detail = Some(error_detail);
        item.updated_at = attempted_at;
        Ok(())
    }

    async fn get(&self, id: Uuid) -> Result<Option<OutboxItem>, OutboxError> {
        let guard = self.inner.lock().expect("in-memory outbox mutex poisoned");
        Ok(guard.items.get(&id).cloned())
    }
}
