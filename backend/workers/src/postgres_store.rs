use async_trait::async_trait;
use chrono::{DateTime, Utc};
use civic1_integrations::CapabilityLevel;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::outbox::{NewOutboxItem, OutboxError, OutboxItem, OutboxStatus, OutboxStore};
use crate::MAX_SUBMISSION_RETRIES;

/// PostgreSQL-backed transactional outbox store using `outbox_items` (migration `0004_outbox.sql`).
pub struct PostgresOutboxStore {
    pool: PgPool,
}

impl PostgresOutboxStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn capability_to_char(level: CapabilityLevel) -> &'static str {
    match level {
        CapabilityLevel::A => "A",
        CapabilityLevel::B => "B",
        CapabilityLevel::C => "C",
        CapabilityLevel::D => "D",
        CapabilityLevel::E => "E",
    }
}

fn char_to_capability(raw: &str) -> Result<CapabilityLevel, OutboxError> {
    match raw.trim() {
        "A" => Ok(CapabilityLevel::A),
        "B" => Ok(CapabilityLevel::B),
        "C" => Ok(CapabilityLevel::C),
        "D" => Ok(CapabilityLevel::D),
        "E" => Ok(CapabilityLevel::E),
        other => Err(OutboxError::InvalidState(format!(
            "unknown capability_level: {other}"
        ))),
    }
}

fn row_to_outbox_item(row: &sqlx::postgres::PgRow) -> Result<OutboxItem, OutboxError> {
    let cap_str: String = row.try_get("capability_level").map_err(db_err)?;
    let status_str: String = row.try_get("status").map_err(db_err)?;
    let retry_count: i32 = row.try_get("retry_count").map_err(db_err)?;
    let max_attempts: i32 = row.try_get("max_attempts").map_err(db_err)?;

    Ok(OutboxItem {
        id: row.try_get("id").map_err(db_err)?,
        grievance_id: row.try_get("grievance_id").map_err(db_err)?,
        authority_id: row.try_get("authority_id").map_err(db_err)?,
        capability_level: char_to_capability(&cap_str)?,
        channel: row.try_get("channel").map_err(db_err)?,
        idempotency_key: row.try_get("idempotency_key").map_err(db_err)?,
        recipient_email: row.try_get("recipient_email").map_err(db_err)?,
        payload: row.try_get("payload").map_err(db_err)?,
        status: status_str.parse()?,
        retry_count: retry_count.max(0) as u32,
        max_attempts: max_attempts.max(1) as u32,
        next_retry_at: row.try_get("next_retry_at").map_err(db_err)?,
        last_attempt_at: row.try_get("last_attempt_at").map_err(db_err)?,
        delivered_at: row.try_get("delivered_at").map_err(db_err)?,
        error_detail: row.try_get("error_detail").map_err(db_err)?,
        created_at: row.try_get("created_at").map_err(db_err)?,
        updated_at: row.try_get("updated_at").map_err(db_err)?,
    })
}

fn db_err(e: sqlx::Error) -> OutboxError {
    OutboxError::Database(e.to_string())
}

/// Mirrors a terminal outbox outcome onto the grievance lifecycle inside the same
/// transaction: the submission attempt row gets its final status, and a grievance
/// still in `submission_attempted` moves to `target_status` with a status event.
async fn sync_grievance_outcome(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    grievance_id: Uuid,
    idempotency_key: &str,
    attempt_status: &str,
    target_status: &str,
    error_detail: Option<&str>,
) -> Result<(), OutboxError> {
    sqlx::query(
        "UPDATE submission_attempts
         SET status = $2, error_detail = $3, completed_at = NOW()
         WHERE idempotency_key = $1",
    )
    .bind(idempotency_key)
    .bind(attempt_status)
    .bind(error_detail)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;

    let moved = sqlx::query(
        "UPDATE grievances
         SET internal_status = $2, updated_at = NOW()
         WHERE id = $1 AND internal_status = 'submission_attempted'",
    )
    .bind(grievance_id)
    .bind(target_status)
    .execute(&mut **tx)
    .await
    .map_err(db_err)?;

    if moved.rows_affected() > 0 {
        sqlx::query(
            "INSERT INTO status_events (
                grievance_id, previous_status, new_status, status_scope, source
             )
             VALUES ($1, 'submission_attempted', $2, 'internal', 'outbox_worker')",
        )
        .bind(grievance_id)
        .bind(target_status)
        .execute(&mut **tx)
        .await
        .map_err(db_err)?;
    }
    Ok(())
}

#[async_trait]
impl OutboxStore for PostgresOutboxStore {
    async fn enqueue(&self, item: NewOutboxItem) -> Result<OutboxItem, OutboxError> {
        let max_attempts = item
            .max_attempts
            .unwrap_or(MAX_SUBMISSION_RETRIES)
            .clamp(1, MAX_SUBMISSION_RETRIES) as i32;
        let next_retry_at = item.next_retry_at.unwrap_or_else(Utc::now);

        let res = sqlx::query(
            r#"
            INSERT INTO outbox_items (
                grievance_id,
                authority_id,
                capability_level,
                channel,
                idempotency_key,
                recipient_email,
                payload,
                status,
                retry_count,
                max_attempts,
                next_retry_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'pending', 0, $8, $9)
            RETURNING id, grievance_id, authority_id, capability_level, channel,
                      idempotency_key, recipient_email, payload, status, retry_count,
                      max_attempts, next_retry_at, last_attempt_at, delivered_at,
                      error_detail, created_at, updated_at
            "#,
        )
        .bind(item.grievance_id)
        .bind(&item.authority_id)
        .bind(capability_to_char(item.capability_level))
        .bind(&item.channel)
        .bind(&item.idempotency_key)
        .bind(&item.recipient_email)
        .bind(&item.payload)
        .bind(max_attempts)
        .bind(next_retry_at)
        .fetch_one(&self.pool)
        .await;

        match res {
            Ok(row) => row_to_outbox_item(&row),
            Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
                Err(OutboxError::DuplicateIdempotencyKey(item.idempotency_key))
            }
            Err(e) => Err(db_err(e)),
        }
    }

    async fn claim_due_pending(
        &self,
        now: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<OutboxItem>, OutboxError> {
        let rows = sqlx::query(
            r#"
            WITH due AS (
                SELECT id
                FROM outbox_items
                WHERE status = 'pending' AND next_retry_at <= $1
                ORDER BY next_retry_at ASC, created_at ASC
                LIMIT $2
                FOR UPDATE SKIP LOCKED
            )
            UPDATE outbox_items o
            SET status = 'in_flight', updated_at = $1
            FROM due
            WHERE o.id = due.id
            RETURNING o.id, o.grievance_id, o.authority_id, o.capability_level, o.channel,
                      o.idempotency_key, o.recipient_email, o.payload, o.status, o.retry_count,
                      o.max_attempts, o.next_retry_at, o.last_attempt_at, o.delivered_at,
                      o.error_detail, o.created_at, o.updated_at
            "#,
        )
        .bind(now)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.iter().map(row_to_outbox_item).collect()
    }

    async fn mark_delivered(
        &self,
        id: Uuid,
        delivered_at: DateTime<Utc>,
    ) -> Result<(), OutboxError> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let row = sqlx::query(
            r#"
            UPDATE outbox_items
            SET status = $2,
                last_attempt_at = $3,
                delivered_at = $3,
                error_detail = NULL,
                updated_at = $3
            WHERE id = $1
            RETURNING grievance_id, idempotency_key
            "#,
        )
        .bind(id)
        .bind(OutboxStatus::Delivered.as_str())
        .bind(delivered_at)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .ok_or(OutboxError::NotFound(id))?;

        let grievance_id: Uuid = row.try_get("grievance_id").map_err(db_err)?;
        let idempotency_key: String = row.try_get("idempotency_key").map_err(db_err)?;
        sync_grievance_outcome(
            &mut tx,
            grievance_id,
            &idempotency_key,
            "delivered_unacknowledged",
            "delivered_but_unacknowledged",
            None,
        )
        .await?;
        tx.commit().await.map_err(db_err)?;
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
        let result = sqlx::query(
            r#"
            UPDATE outbox_items
            SET status = $2,
                retry_count = $3,
                next_retry_at = $4,
                last_attempt_at = $5,
                error_detail = $6,
                updated_at = $5
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(OutboxStatus::Pending.as_str())
        .bind(retry_count as i32)
        .bind(next_retry_at)
        .bind(attempted_at)
        .bind(error_detail)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;

        if result.rows_affected() == 0 {
            return Err(OutboxError::NotFound(id));
        }
        Ok(())
    }

    async fn defer_circuit_open(
        &self,
        id: Uuid,
        next_retry_at: DateTime<Utc>,
        error_detail: String,
    ) -> Result<(), OutboxError> {
        let result = sqlx::query(
            r#"
            UPDATE outbox_items
            SET status = $2,
                next_retry_at = $3,
                error_detail = $4,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(OutboxStatus::Pending.as_str())
        .bind(next_retry_at)
        .bind(error_detail)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;

        if result.rows_affected() == 0 {
            return Err(OutboxError::NotFound(id));
        }
        Ok(())
    }

    async fn mark_dead_letter(
        &self,
        id: Uuid,
        retry_count: u32,
        error_detail: String,
        attempted_at: DateTime<Utc>,
    ) -> Result<(), OutboxError> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let row = sqlx::query(
            r#"
            UPDATE outbox_items
            SET status = $2,
                retry_count = $3,
                last_attempt_at = $4,
                error_detail = $5,
                updated_at = $4
            WHERE id = $1
            RETURNING grievance_id, idempotency_key
            "#,
        )
        .bind(id)
        .bind(OutboxStatus::DeadLetter.as_str())
        .bind(retry_count as i32)
        .bind(attempted_at)
        .bind(&error_detail)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .ok_or(OutboxError::NotFound(id))?;

        let grievance_id: Uuid = row.try_get("grievance_id").map_err(db_err)?;
        let idempotency_key: String = row.try_get("idempotency_key").map_err(db_err)?;
        sync_grievance_outcome(
            &mut tx,
            grievance_id,
            &idempotency_key,
            "failed",
            "submission_failed",
            Some(&error_detail),
        )
        .await?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    async fn get(&self, id: Uuid) -> Result<Option<OutboxItem>, OutboxError> {
        let row = sqlx::query(
            r#"
            SELECT id, grievance_id, authority_id, capability_level, channel,
                   idempotency_key, recipient_email, payload, status, retry_count,
                   max_attempts, next_retry_at, last_attempt_at, delivered_at,
                   error_detail, created_at, updated_at
            FROM outbox_items
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        match row {
            Some(r) => Ok(Some(row_to_outbox_item(&r)?)),
            None => Ok(None),
        }
    }
}
