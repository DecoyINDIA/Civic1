use super::{
    status_to_str, str_to_status, str_to_visibility, visibility_to_str, AdminMetrics, AuditEvent,
    AuthoritySeed, CategorySeed, CommentRecord, EvidenceRecord, GrievanceRecord, ModerationCase,
    NewEvidence, NewGrievance, NotificationRecord, OfficialEmailOutbox, OtpRecord, RateLimitStatus,
    RepoError, Repository, StatusEventRecord, UserRecord,
};
use async_trait::async_trait;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use civic1_domain::{approx_public_coord, GrievanceStatus};
use civic1_integrations::{AuthorityRecord, CapabilityLevel};
use serde_json::{json, Value};
use sqlx::{postgres::PgRow, PgPool, Row};
use uuid::Uuid;

pub const REQUIRED_TABLES: &[&str] = &[
    "users",
    "user_identities",
    "otp_challenges",
    "auth_sessions",
    "categories",
    "authorities",
    "authority_contact_channels",
    "grievances",
    "grievance_locations",
    "evidence",
    "submission_attempts",
    "official_grievance_references",
    "status_events",
    "escalation_requests",
    "community_confirmations",
    "comments",
    "moderation_cases",
    "notification_deliveries",
    "audit_events",
    "auth_rate_limits",
    "outbox_items",
];

pub const REQUIRED_COLUMNS: &[(&str, &str)] = &[
    ("otp_challenges", "identifier_hash"),
    ("auth_sessions", "token_hash"),
    ("auth_sessions", "session_id"),
    ("auth_sessions", "refresh_token_hash"),
    ("auth_sessions", "refresh_expires_at"),
    ("auth_rate_limits", "locked_until"),
    ("grievances", "public_redacted_description"),
    ("evidence", "filename"),
    ("evidence", "mime_type"),
    ("evidence", "size_bytes"),
    ("evidence", "exif_stripped"),
    ("evidence", "malware_scan_status"),
    ("evidence", "quarantined_reason"),
    ("evidence", "scanned_at"),
    ("evidence", "storage_backend"),
    ("notification_deliveries", "read_flag"),
];

const GRIEVANCE_SELECT: &str = r#"
    SELECT
        g.id,
        g.civic1_code,
        g.reporter_user_id,
        g.category_id,
        COALESCE(g.subcategory_id, 'general_other') AS subcategory_id,
        g.title,
        g.original_description,
        COALESCE(g.public_redacted_description, g.original_description) AS public_redacted_description,
        g.visibility,
        g.internal_status,
        g.official_status,
        (
            SELECT ogr.official_reference_number
            FROM official_grievance_references ogr
            WHERE ogr.grievance_id = g.id
            ORDER BY ogr.recorded_at DESC
            LIMIT 1
        ) AS official_reference,
        COALESCE(g.assigned_authority_id, '') AS assigned_authority_id,
        ST_Y(gl.exact_geom)::float8 AS latitude,
        ST_X(gl.exact_geom)::float8 AS longitude,
        ST_Y(gl.public_approx_geom)::float8 AS public_latitude,
        ST_X(gl.public_approx_geom)::float8 AS public_longitude,
        g.emergency_detected,
        g.created_at
    FROM grievances g
    JOIN grievance_locations gl ON gl.grievance_id = g.id
"#;

fn parse_capability(s: &str) -> CapabilityLevel {
    match s.trim() {
        "A" => CapabilityLevel::A,
        "B" => CapabilityLevel::B,
        "C" => CapabilityLevel::C,
        "D" => CapabilityLevel::D,
        _ => CapabilityLevel::E,
    }
}

fn capability_char(c: CapabilityLevel) -> &'static str {
    match c {
        CapabilityLevel::A => "A",
        CapabilityLevel::B => "B",
        CapabilityLevel::C => "C",
        CapabilityLevel::D => "D",
        CapabilityLevel::E => "E",
    }
}

fn row_to_user(row: &PgRow) -> Result<UserRecord, RepoError> {
    let id: Uuid = row.try_get("id")?;
    let created_at: DateTime<Utc> = row.try_get("created_at")?;
    Ok(UserRecord {
        id: id.to_string(),
        display_name: row
            .try_get::<Option<String>, _>("display_name")?
            .unwrap_or_else(|| "Citizen".to_string()),
        preferred_language: row.try_get("preferred_language")?,
        role: row.try_get("role")?,
        status: row.try_get("status")?,
        created_at: created_at.to_rfc3339(),
    })
}

fn row_to_grievance(row: &PgRow) -> Result<GrievanceRecord, RepoError> {
    let id: Uuid = row.try_get("id")?;
    let reporter_user_id: Uuid = row.try_get("reporter_user_id")?;
    let vis_str: String = row.try_get("visibility")?;
    let status_str: String = row.try_get("internal_status")?;
    let created_at: DateTime<Utc> = row.try_get("created_at")?;
    Ok(GrievanceRecord {
        id: id.to_string(),
        civic1_code: row.try_get("civic1_code")?,
        reporter_user_id: reporter_user_id.to_string(),
        category_id: row.try_get("category_id")?,
        subcategory_id: row.try_get("subcategory_id")?,
        title: row.try_get("title")?,
        original_description: row.try_get("original_description")?,
        public_redacted_description: row.try_get("public_redacted_description")?,
        visibility: str_to_visibility(&vis_str)?,
        internal_status: str_to_status(&status_str)?,
        official_status: row.try_get("official_status")?,
        official_reference: row.try_get("official_reference")?,
        assigned_authority_id: row.try_get("assigned_authority_id")?,
        latitude: row.try_get("latitude")?,
        longitude: row.try_get("longitude")?,
        public_latitude: row.try_get("public_latitude")?,
        public_longitude: row.try_get("public_longitude")?,
        emergency_detected: row.try_get("emergency_detected")?,
        created_at: created_at.to_rfc3339(),
    })
}

pub struct PostgresRepository {
    pool: PgPool,
}

impl PostgresRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn connect(database_url: &str) -> Result<Self, RepoError> {
        let pool = PgPool::connect(database_url).await?;
        Ok(Self { pool })
    }

    pub async fn run_migrations(&self) -> Result<(), RepoError> {
        sqlx::migrate!("../migrations").run(&self.pool).await?;
        Ok(())
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Verifies that every table and extended column expected by this repository
    /// actually exists in the connected PostgreSQL schema.
    pub async fn verify_schema_parity(&self) -> Result<(), RepoError> {
        let rows = sqlx::query(
            "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public'",
        )
        .fetch_all(&self.pool)
        .await?;
        let present: std::collections::HashSet<String> = rows
            .into_iter()
            .filter_map(|r| r.try_get::<String, _>("table_name").ok())
            .collect();

        for table in REQUIRED_TABLES {
            if !present.contains(*table) {
                return Err(RepoError::InvalidData(format!(
                    "Schema parity failure: missing table '{table}'"
                )));
            }
        }

        for (table, col) in REQUIRED_COLUMNS {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS (
                    SELECT 1 FROM information_schema.columns
                    WHERE table_schema = 'public' AND table_name = $1 AND column_name = $2
                )",
            )
            .bind(*table)
            .bind(*col)
            .fetch_one(&self.pool)
            .await?;
            if !exists {
                return Err(RepoError::InvalidData(format!(
                    "Schema parity failure: missing column '{table}.{col}'"
                )));
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn submission_transaction(
        &self,
        grievance_id: Uuid,
        authority_id: &str,
        adapter_name: &str,
        capability_level: &str,
        idempotency_key: &str,
        submission_status: &str,
        new_status: GrievanceStatus,
        actor_id: Uuid,
        outbox: Option<&OfficialEmailOutbox>,
    ) -> Result<(), RepoError> {
        let mut tx = self.pool.begin().await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM submission_attempts WHERE idempotency_key = $1)",
        )
        .bind(idempotency_key)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(RepoError::DuplicateSubmission(idempotency_key.to_string()));
        }

        let prev: Option<String> =
            sqlx::query_scalar("SELECT internal_status FROM grievances WHERE id = $1 FOR UPDATE")
                .bind(grievance_id)
                .fetch_optional(&mut *tx)
                .await?;

        sqlx::query(
            r#"
            INSERT INTO submission_attempts (
                grievance_id, authority_id, adapter_name, capability_level,
                idempotency_key, attempt_number, status, completed_at
            )
            VALUES ($1, $2, $3, $4, $5, 1, $6, NOW())
            "#,
        )
        .bind(grievance_id)
        .bind(authority_id)
        .bind(adapter_name)
        .bind(capability_level)
        .bind(idempotency_key)
        .bind(submission_status)
        .execute(&mut *tx)
        .await?;

        let new_status_str = status_to_str(new_status);
        sqlx::query(
            "UPDATE grievances
             SET internal_status = $2,
                 citizen_confirmed_at = COALESCE(citizen_confirmed_at, NOW()),
                 updated_at = NOW()
             WHERE id = $1",
        )
        .bind(grievance_id)
        .bind(&new_status_str)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO status_events (
                grievance_id, previous_status, new_status, status_scope, source, actor_id
            )
            VALUES ($1, $2, $3, 'internal', 'submission_adapter', $4)
            "#,
        )
        .bind(grievance_id)
        .bind(prev)
        .bind(&new_status_str)
        .bind(actor_id)
        .execute(&mut *tx)
        .await?;

        if let Some(outbox) = outbox {
            sqlx::query(
                r#"
                INSERT INTO outbox_items (
                    grievance_id, authority_id, capability_level, channel,
                    idempotency_key, recipient_email, payload, status
                )
                VALUES ($1, $2, 'B', 'official_email', $3, $4, $5, 'pending')
                "#,
            )
            .bind(grievance_id)
            .bind(authority_id)
            .bind(idempotency_key)
            .bind(&outbox.recipient_email)
            .bind(&outbox.payload)
            .execute(&mut *tx)
            .await
            .map_err(|e| match e {
                sqlx::Error::Database(db) if db.is_unique_violation() => {
                    RepoError::DuplicateSubmission(idempotency_key.to_string())
                }
                other => RepoError::Database(other),
            })?;
        }

        tx.commit().await?;
        Ok(())
    }
}

#[async_trait]
impl Repository for PostgresRepository {
    async fn seed_reference_data(
        &self,
        categories: &[CategorySeed],
        authorities: &[AuthoritySeed],
    ) -> Result<(), RepoError> {
        let mut tx = self.pool.begin().await?;
        for cat in categories {
            sqlx::query(
                r#"
                INSERT INTO categories (id, name_json, default_visibility, emergency_flag, pilot_supported, active)
                VALUES ($1, $2, $3, $4, $5, TRUE)
                ON CONFLICT (id) DO UPDATE SET
                    name_json = EXCLUDED.name_json,
                    default_visibility = EXCLUDED.default_visibility,
                    emergency_flag = EXCLUDED.emergency_flag,
                    pilot_supported = EXCLUDED.pilot_supported,
                    updated_at = NOW()
                "#,
            )
            .bind(&cat.id)
            .bind(&cat.name_json)
            .bind(&cat.default_visibility)
            .bind(cat.emergency_flag)
            .bind(cat.pilot_supported)
            .execute(&mut *tx)
            .await?;
        }

        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        for auth in authorities {
            sqlx::query(
                r#"
                INSERT INTO authorities (
                    id, official_name, government_level, state, district, municipality,
                    official_grievance_portal, submission_capability_level,
                    verification_source, last_verified_at, operational_status
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'active')
                ON CONFLICT (id) DO UPDATE SET
                    official_name = EXCLUDED.official_name,
                    official_grievance_portal = EXCLUDED.official_grievance_portal,
                    submission_capability_level = EXCLUDED.submission_capability_level,
                    updated_at = NOW()
                "#,
            )
            .bind(&auth.record.id)
            .bind(&auth.record.official_name)
            .bind(&auth.government_level)
            .bind(&auth.state)
            .bind(&auth.district)
            .bind(&auth.municipality)
            .bind(&auth.record.official_grievance_portal)
            .bind(capability_char(auth.record.submission_capability_level))
            .bind(&auth.verification_source)
            .bind(today)
            .execute(&mut *tx)
            .await?;

            if let Some(email) = auth
                .record
                .verified_email
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                let exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS (
                        SELECT 1 FROM authority_contact_channels
                        WHERE authority_id = $1 AND channel_type = 'official_email'
                    )",
                )
                .bind(&auth.record.id)
                .fetch_one(&mut *tx)
                .await?;
                if !exists {
                    sqlx::query(
                        r#"
                        INSERT INTO authority_contact_channels (
                            authority_id, channel_type, channel_value, verified, verification_source, last_verified_at
                        )
                        VALUES ($1, 'official_email', $2, TRUE, $3, $4)
                        "#,
                    )
                    .bind(&auth.record.id)
                    .bind(email)
                    .bind(&auth.verification_source)
                    .bind(today)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(())
    }

    async fn get_authority(&self, id: &str) -> Result<Option<AuthorityRecord>, RepoError> {
        let row = sqlx::query(
            r#"
            SELECT
                a.id,
                a.official_name,
                a.submission_capability_level::text AS level,
                a.official_grievance_portal,
                (
                    SELECT acc.channel_value
                    FROM authority_contact_channels acc
                    WHERE acc.authority_id = a.id AND acc.channel_type = 'official_email' AND acc.verified = TRUE
                    LIMIT 1
                ) AS verified_email
            FROM authorities a
            WHERE a.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| AuthorityRecord {
            id: r.get("id"),
            official_name: r.get("official_name"),
            submission_capability_level: parse_capability(r.get::<String, _>("level").as_str()),
            verified_email: r.get("verified_email"),
            official_grievance_portal: r.get("official_grievance_portal"),
        }))
    }

    async fn list_authorities(&self) -> Result<Vec<AuthorityRecord>, RepoError> {
        let rows = sqlx::query(
            r#"
            SELECT
                a.id,
                a.official_name,
                a.submission_capability_level::text AS level,
                a.official_grievance_portal,
                (
                    SELECT acc.channel_value
                    FROM authority_contact_channels acc
                    WHERE acc.authority_id = a.id AND acc.channel_type = 'official_email' AND acc.verified = TRUE
                    LIMIT 1
                ) AS verified_email
            FROM authorities a
            ORDER BY a.id
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| AuthorityRecord {
                id: r.get("id"),
                official_name: r.get("official_name"),
                submission_capability_level: parse_capability(r.get::<String, _>("level").as_str()),
                verified_email: r.get("verified_email"),
                official_grievance_portal: r.get("official_grievance_portal"),
            })
            .collect())
    }

    async fn upsert_otp(
        &self,
        identifier_hash: &str,
        channel: &str,
        code: &str,
        issued_at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError> {
        sqlx::query(
            r#"
            INSERT INTO otp_challenges (identifier_hash, channel, code, attempts, issued_at, expires_at)
            VALUES ($1, $2, $3, 0, $4, $5)
            ON CONFLICT (identifier_hash) DO UPDATE SET
                channel = EXCLUDED.channel,
                code = EXCLUDED.code,
                attempts = 0,
                issued_at = EXCLUDED.issued_at,
                expires_at = EXCLUDED.expires_at
            "#,
        )
        .bind(identifier_hash)
        .bind(channel)
        .bind(code)
        .bind(issued_at)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_otp(&self, identifier_hash: &str) -> Result<Option<OtpRecord>, RepoError> {
        let row = sqlx::query(
            "SELECT identifier_hash, channel, code, attempts, issued_at, expires_at
             FROM otp_challenges WHERE identifier_hash = $1",
        )
        .bind(identifier_hash)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| OtpRecord {
            identifier_hash: r.get::<String, _>("identifier_hash").trim().to_string(),
            channel: r.get("channel"),
            code: r.get("code"),
            attempts: r.get::<i32, _>("attempts") as u32,
            issued_at: r.get("issued_at"),
            expires_at: r.get("expires_at"),
        }))
    }

    async fn increment_otp_attempts(&self, identifier_hash: &str) -> Result<u32, RepoError> {
        let attempts: Option<i32> = sqlx::query_scalar(
            "UPDATE otp_challenges SET attempts = attempts + 1
             WHERE identifier_hash = $1 RETURNING attempts",
        )
        .bind(identifier_hash)
        .fetch_optional(&self.pool)
        .await?;
        attempts
            .map(|a| a as u32)
            .ok_or_else(|| RepoError::NotFound("otp".to_string()))
    }

    async fn delete_otp(&self, identifier_hash: &str) -> Result<(), RepoError> {
        sqlx::query("DELETE FROM otp_challenges WHERE identifier_hash = $1")
            .bind(identifier_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn get_or_create_citizen(
        &self,
        provider: &str,
        identifier_hash: &str,
        display_name: &str,
        language: &str,
    ) -> Result<UserRecord, RepoError> {
        let mut tx = self.pool.begin().await?;
        let existing_uid: Option<Uuid> = sqlx::query_scalar(
            "SELECT user_id FROM user_identities WHERE provider = $1 AND provider_subject_hash = $2",
        )
        .bind(provider)
        .bind(identifier_hash)
        .fetch_optional(&mut *tx)
        .await?;

        let user_row = if let Some(uid) = existing_uid {
            sqlx::query(
                "SELECT id, display_name, preferred_language, role, status, created_at
                 FROM users WHERE id = $1",
            )
            .bind(uid)
            .fetch_one(&mut *tx)
            .await?
        } else {
            let uid = Uuid::new_v4();
            let u_row = sqlx::query(
                r#"
                INSERT INTO users (id, display_name, preferred_language, role, status)
                VALUES ($1, $2, $3, 'citizen', 'active')
                RETURNING id, display_name, preferred_language, role, status, created_at
                "#,
            )
            .bind(uid)
            .bind(display_name)
            .bind(language)
            .fetch_one(&mut *tx)
            .await?;

            sqlx::query(
                r#"
                INSERT INTO user_identities (user_id, provider, provider_subject_hash, verified_at)
                VALUES ($1, $2, $3, NOW())
                "#,
            )
            .bind(uid)
            .bind(provider)
            .bind(identifier_hash)
            .execute(&mut *tx)
            .await?;
            u_row
        };
        tx.commit().await?;
        row_to_user(&user_row)
    }

    async fn create_session(
        &self,
        token_hash: &str,
        user_id: Uuid,
        role: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError> {
        sqlx::query(
            r#"
            INSERT INTO auth_sessions (token_hash, user_id, role, expires_at)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(token_hash)
        .bind(user_id)
        .bind(role)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn create_auth_session(
        &self,
        session_id: Uuid,
        token_hash: &str,
        user_id: Uuid,
        role: &str,
        expires_at: DateTime<Utc>,
        refresh_token_hash: &str,
        refresh_expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError> {
        sqlx::query(
            r#"
            INSERT INTO auth_sessions (
                session_id, token_hash, user_id, role, expires_at,
                refresh_token_hash, refresh_expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(session_id)
        .bind(token_hash)
        .bind(user_id)
        .bind(role)
        .bind(expires_at)
        .bind(refresh_token_hash)
        .bind(refresh_expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_session_user(
        &self,
        token_hash: &str,
    ) -> Result<Option<(UserRecord, String)>, RepoError> {
        let row = sqlx::query(
            r#"
            SELECT u.id, u.display_name, u.preferred_language, u.role, u.status, u.created_at,
                   s.role AS session_role
            FROM auth_sessions s
            JOIN users u ON u.id = s.user_id
            WHERE s.token_hash = $1
              AND s.revoked_at IS NULL
              AND s.expires_at > NOW()
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => {
                let role: String = r.get("session_role");
                Ok(Some((row_to_user(&r)?, role)))
            }
            None => Ok(None),
        }
    }

    async fn get_session_user_by_id(
        &self,
        session_id: Uuid,
    ) -> Result<Option<(UserRecord, String)>, RepoError> {
        let row = sqlx::query(
            r#"
            SELECT u.id, u.display_name, u.preferred_language, u.role, u.status, u.created_at,
                   s.role AS session_role
            FROM auth_sessions s
            JOIN users u ON u.id = s.user_id
            WHERE s.session_id = $1
              AND s.revoked_at IS NULL
              AND s.expires_at > NOW()
            "#,
        )
        .bind(session_id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => {
                let role: String = r.get("session_role");
                Ok(Some((row_to_user(&r)?, role)))
            }
            None => Ok(None),
        }
    }

    async fn rotate_refresh_session(
        &self,
        current_refresh_hash: &str,
        new_refresh_hash: &str,
        new_expires_at: DateTime<Utc>,
        new_refresh_expires_at: DateTime<Utc>,
    ) -> Result<Option<(Uuid, UserRecord, String)>, RepoError> {
        let row = sqlx::query(
            r#"
            UPDATE auth_sessions s
            SET refresh_token_hash = $2,
                expires_at = $3,
                refresh_expires_at = $4,
                last_refreshed_at = NOW()
            FROM users u
            WHERE s.user_id = u.id
              AND s.refresh_token_hash = $1
              AND s.revoked_at IS NULL
              AND s.refresh_expires_at > NOW()
              AND s.session_id IS NOT NULL
              AND u.status = 'active'
            RETURNING s.session_id, s.role AS session_role,
                      u.id, u.display_name, u.preferred_language, u.role, u.status, u.created_at
            "#,
        )
        .bind(current_refresh_hash)
        .bind(new_refresh_hash)
        .bind(new_expires_at)
        .bind(new_refresh_expires_at)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => {
                let sid: Uuid = r.get("session_id");
                let role: String = r.get("session_role");
                Ok(Some((sid, row_to_user(&r)?, role)))
            }
            None => Ok(None),
        }
    }

    async fn revoke_session(&self, session_id: Uuid) -> Result<bool, RepoError> {
        let res = sqlx::query(
            r#"
            UPDATE auth_sessions
            SET revoked_at = NOW(), refresh_token_hash = NULL
            WHERE session_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(session_id)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    async fn check_rate_limit(
        &self,
        scope: &str,
        identifier_hash: &str,
        now: DateTime<Utc>,
        window_seconds: i64,
        max_attempts: u32,
    ) -> Result<RateLimitStatus, RepoError> {
        let row = sqlx::query(
            "SELECT window_start, attempt_count, locked_until
             FROM auth_rate_limits
             WHERE scope = $1 AND identifier_hash = $2",
        )
        .bind(scope)
        .bind(identifier_hash)
        .fetch_optional(&self.pool)
        .await?;

        let Some(r) = row else {
            return Ok(RateLimitStatus {
                allowed: true,
                locked_until: None,
                remaining: max_attempts,
            });
        };
        let window_start: DateTime<Utc> = r.get("window_start");
        let attempt_count: i32 = r.get("attempt_count");
        let locked_until: Option<DateTime<Utc>> = r.get("locked_until");

        if let Some(lu) = locked_until {
            if now < lu {
                return Ok(RateLimitStatus {
                    allowed: false,
                    locked_until: Some(lu),
                    remaining: 0,
                });
            }
        }
        if now.signed_duration_since(window_start) >= Duration::seconds(window_seconds) {
            return Ok(RateLimitStatus {
                allowed: true,
                locked_until: None,
                remaining: max_attempts,
            });
        }
        let count = attempt_count.max(0) as u32;
        Ok(RateLimitStatus {
            allowed: count < max_attempts,
            locked_until,
            remaining: max_attempts.saturating_sub(count),
        })
    }

    async fn check_and_record_rate_limit(
        &self,
        scope: &str,
        identifier_hash: &str,
        now: DateTime<Utc>,
        window_seconds: i64,
        max_attempts: u32,
        lockout_seconds: Option<i64>,
    ) -> Result<RateLimitStatus, RepoError> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT window_start, attempt_count, locked_until
             FROM auth_rate_limits
             WHERE scope = $1 AND identifier_hash = $2
             FOR UPDATE",
        )
        .bind(scope)
        .bind(identifier_hash)
        .fetch_optional(&mut *tx)
        .await?;

        let (mut window_start, mut attempt_count, mut locked_until) = match row {
            Some(r) => (
                r.get::<DateTime<Utc>, _>("window_start"),
                r.get::<i32, _>("attempt_count").max(0) as u32,
                r.get::<Option<DateTime<Utc>>, _>("locked_until"),
            ),
            None => (now, 0u32, None),
        };

        if let Some(lu) = locked_until {
            if now < lu {
                tx.commit().await?;
                return Ok(RateLimitStatus {
                    allowed: false,
                    locked_until: Some(lu),
                    remaining: 0,
                });
            }
            window_start = now;
            attempt_count = 0;
            locked_until = None;
        }

        if now.signed_duration_since(window_start) >= Duration::seconds(window_seconds) {
            window_start = now;
            attempt_count = 0;
            locked_until = None;
        }

        attempt_count += 1;
        let allowed = attempt_count <= max_attempts;
        if !allowed {
            if let Some(lock_secs) = lockout_seconds {
                locked_until = Some(now + Duration::seconds(lock_secs));
            }
        }

        sqlx::query(
            r#"
            INSERT INTO auth_rate_limits (scope, identifier_hash, window_start, attempt_count, locked_until)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (scope, identifier_hash) DO UPDATE SET
                window_start = EXCLUDED.window_start,
                attempt_count = EXCLUDED.attempt_count,
                locked_until = EXCLUDED.locked_until
            "#,
        )
        .bind(scope)
        .bind(identifier_hash)
        .bind(window_start)
        .bind(attempt_count as i32)
        .bind(locked_until)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        Ok(RateLimitStatus {
            allowed,
            locked_until,
            remaining: if allowed {
                max_attempts.saturating_sub(attempt_count)
            } else {
                0
            },
        })
    }

    async fn clear_rate_limit(&self, scope: &str, identifier_hash: &str) -> Result<(), RepoError> {
        sqlx::query("DELETE FROM auth_rate_limits WHERE scope = $1 AND identifier_hash = $2")
            .bind(scope)
            .bind(identifier_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn get_user(&self, user_id: Uuid) -> Result<Option<UserRecord>, RepoError> {
        let row = sqlx::query(
            "SELECT id, display_name, preferred_language, role, status, created_at
             FROM users WHERE id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(row_to_user).transpose()
    }

    async fn update_user_profile(
        &self,
        user_id: Uuid,
        display_name: Option<String>,
        preferred_language: Option<String>,
    ) -> Result<Option<UserRecord>, RepoError> {
        let row = sqlx::query(
            r#"
            UPDATE users
            SET display_name = COALESCE($2, display_name),
                preferred_language = COALESCE($3, preferred_language),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, display_name, preferred_language, role, status, created_at
            "#,
        )
        .bind(user_id)
        .bind(display_name)
        .bind(preferred_language)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(row_to_user).transpose()
    }

    async fn delete_user_account(&self, user_id: Uuid) -> Result<(), RepoError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "UPDATE users SET display_name = 'Deleted User', status = 'deleted', updated_at = NOW()
             WHERE id = $1",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE grievances
             SET original_description = '[REDACTED_DELETED_USER]',
                 public_redacted_description = '[REDACTED_DELETED_USER]',
                 updated_at = NOW()
             WHERE reporter_user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        // Scrub exact coordinates for deleted user's grievances to approx public coords
        let g_rows = sqlx::query(
            "SELECT gl.grievance_id, ST_Y(gl.exact_geom)::float8 AS lat, ST_X(gl.exact_geom)::float8 AS lon
             FROM grievance_locations gl
             JOIN grievances g ON g.id = gl.grievance_id
             WHERE g.reporter_user_id = $1",
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;

        for r in g_rows {
            let gid: Uuid = r.get("grievance_id");
            let lat = approx_public_coord(r.get("lat"));
            let lon = approx_public_coord(r.get("lon"));
            sqlx::query(
                "UPDATE grievance_locations
                 SET exact_geom = ST_SetSRID(ST_MakePoint($2, $3), 4326)
                 WHERE grievance_id = $1",
            )
            .bind(gid)
            .bind(lon)
            .bind(lat)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query("UPDATE auth_sessions SET revoked_at = NOW() WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn get_grievance_by_idempotency_key(
        &self,
        key: &str,
    ) -> Result<Option<GrievanceRecord>, RepoError> {
        let sql = format!("{GRIEVANCE_SELECT} WHERE g.idempotency_key = $1");
        let row = sqlx::query(&sql)
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(row_to_grievance).transpose()
    }

    async fn create_grievance(&self, input: NewGrievance) -> Result<GrievanceRecord, RepoError> {
        let mut tx = self.pool.begin().await?;
        let status_str = status_to_str(input.internal_status);
        let vis_str = visibility_to_str(input.visibility);

        sqlx::query(
            r#"
            INSERT INTO grievances (
                id, civic1_code, reporter_user_id, category_id, subcategory_id,
                title, original_description, public_redacted_description,
                visibility, internal_status, assigned_authority_id,
                emergency_detected, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            "#,
        )
        .bind(input.id)
        .bind(&input.civic1_code)
        .bind(input.reporter_user_id)
        .bind(&input.category_id)
        .bind(&input.subcategory_id)
        .bind(&input.title)
        .bind(&input.original_description)
        .bind(&input.public_redacted_description)
        .bind(vis_str)
        .bind(&status_str)
        .bind(&input.assigned_authority_id)
        .bind(input.emergency_detected)
        .bind(&input.idempotency_key)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO grievance_locations (grievance_id, exact_geom, public_approx_geom)
            VALUES (
                $1,
                ST_SetSRID(ST_MakePoint($2, $3), 4326),
                CASE
                    WHEN $4::float8 IS NOT NULL AND $5::float8 IS NOT NULL
                    THEN ST_SetSRID(ST_MakePoint($4, $5), 4326)
                    ELSE NULL
                END
            )
            "#,
        )
        .bind(input.id)
        .bind(input.longitude)
        .bind(input.latitude)
        .bind(input.public_longitude)
        .bind(input.public_latitude)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO status_events (
                grievance_id, previous_status, new_status, status_scope, source, actor_id
            )
            VALUES ($1, NULL, $2, 'internal', 'citizen_intake', $3)
            "#,
        )
        .bind(input.id)
        .bind(&status_str)
        .bind(input.reporter_user_id)
        .execute(&mut *tx)
        .await?;

        let sql = format!("{GRIEVANCE_SELECT} WHERE g.id = $1");
        let row = sqlx::query(&sql).bind(input.id).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        row_to_grievance(&row)
    }

    async fn get_grievance(&self, id: Uuid) -> Result<Option<GrievanceRecord>, RepoError> {
        let sql = format!("{GRIEVANCE_SELECT} WHERE g.id = $1");
        let row = sqlx::query(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(row_to_grievance).transpose()
    }

    async fn list_grievances_by_reporter(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<GrievanceRecord>, RepoError> {
        let sql =
            format!("{GRIEVANCE_SELECT} WHERE g.reporter_user_id = $1 ORDER BY g.created_at DESC");
        let rows = sqlx::query(&sql)
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(row_to_grievance).collect()
    }

    async fn list_public_grievances(
        &self,
        category_id: Option<&str>,
    ) -> Result<Vec<GrievanceRecord>, RepoError> {
        let rows = if let Some(cat) = category_id {
            let sql = format!(
                "{GRIEVANCE_SELECT} WHERE g.visibility = 'public' AND g.category_id = $1 ORDER BY g.created_at DESC"
            );
            sqlx::query(&sql).bind(cat).fetch_all(&self.pool).await?
        } else {
            let sql = format!(
                "{GRIEVANCE_SELECT} WHERE g.visibility = 'public' ORDER BY g.created_at DESC"
            );
            sqlx::query(&sql).fetch_all(&self.pool).await?
        };
        rows.iter().map(row_to_grievance).collect()
    }

    async fn list_grievance_timeline(
        &self,
        grievance_id: Uuid,
    ) -> Result<Vec<StatusEventRecord>, RepoError> {
        let rows = sqlx::query(
            r#"
            SELECT id, grievance_id, previous_status, new_status, status_scope, source,
                   actor_id, official_reference, occurred_at
            FROM status_events
            WHERE grievance_id = $1
            ORDER BY occurred_at ASC
            "#,
        )
        .bind(grievance_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let id: Uuid = r.get("id");
                let gid: Uuid = r.get("grievance_id");
                let actor: Option<Uuid> = r.get("actor_id");
                let occurred_at: DateTime<Utc> = r.get("occurred_at");
                StatusEventRecord {
                    id: id.to_string(),
                    grievance_id: gid.to_string(),
                    previous_status: r.get("previous_status"),
                    new_status: r.get("new_status"),
                    status_scope: r.get("status_scope"),
                    source: r.get("source"),
                    actor_id: actor.map(|u| u.to_string()),
                    official_reference: r.get("official_reference"),
                    occurred_at: occurred_at.to_rfc3339(),
                }
            })
            .collect())
    }

    async fn record_submission_and_transition(
        &self,
        grievance_id: Uuid,
        authority_id: &str,
        adapter_name: &str,
        capability_level: &str,
        idempotency_key: &str,
        submission_status: &str,
        new_status: GrievanceStatus,
        actor_id: Uuid,
    ) -> Result<(), RepoError> {
        self.submission_transaction(
            grievance_id,
            authority_id,
            adapter_name,
            capability_level,
            idempotency_key,
            submission_status,
            new_status,
            actor_id,
            None,
        )
        .await
    }

    async fn record_submission_with_official_email(
        &self,
        grievance_id: Uuid,
        authority_id: &str,
        adapter_name: &str,
        idempotency_key: &str,
        submission_status: &str,
        new_status: GrievanceStatus,
        actor_id: Uuid,
        outbox: OfficialEmailOutbox,
    ) -> Result<(), RepoError> {
        self.submission_transaction(
            grievance_id,
            authority_id,
            adapter_name,
            "B",
            idempotency_key,
            submission_status,
            new_status,
            actor_id,
            Some(&outbox),
        )
        .await
    }

    async fn list_clean_evidence_hashes(
        &self,
        grievance_id: Uuid,
    ) -> Result<Vec<String>, RepoError> {
        let hashes: Vec<String> = sqlx::query_scalar(
            "SELECT sha256_hash FROM evidence
             WHERE grievance_id = $1 AND malware_scan_status = 'clean'
             ORDER BY created_at ASC",
        )
        .bind(grievance_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(hashes.into_iter().map(|h| h.trim().to_string()).collect())
    }

    async fn record_official_reference(
        &self,
        grievance_id: Uuid,
        authority_id: &str,
        official_reference: &str,
        actor_id: Uuid,
    ) -> Result<(), RepoError> {
        let mut tx = self.pool.begin().await?;
        let prev: Option<String> =
            sqlx::query_scalar("SELECT internal_status FROM grievances WHERE id = $1 FOR UPDATE")
                .bind(grievance_id)
                .fetch_optional(&mut *tx)
                .await?;

        sqlx::query(
            r#"
            INSERT INTO official_grievance_references (
                grievance_id, authority_id, official_reference_number, source, verified
            )
            VALUES ($1, $2, $3, 'citizen_recorded', TRUE)
            "#,
        )
        .bind(grievance_id)
        .bind(authority_id)
        .bind(official_reference)
        .execute(&mut *tx)
        .await?;

        let ack_str = status_to_str(GrievanceStatus::OfficiallyAcknowledged);
        sqlx::query(
            "UPDATE grievances
             SET internal_status = $2,
                 official_status = 'officially_acknowledged',
                 updated_at = NOW()
             WHERE id = $1",
        )
        .bind(grievance_id)
        .bind(&ack_str)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO status_events (
                grievance_id, previous_status, new_status, status_scope, source, actor_id, official_reference
            )
            VALUES ($1, $2, $3, 'official', 'citizen_recorded', $4, $5)
            "#,
        )
        .bind(grievance_id)
        .bind(prev)
        .bind(&ack_str)
        .bind(actor_id)
        .bind(official_reference)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn update_grievance_status(
        &self,
        grievance_id: Uuid,
        new_status: GrievanceStatus,
        actor_id: Option<Uuid>,
        source: &str,
        supporting_info: Value,
    ) -> Result<(), RepoError> {
        let mut tx = self.pool.begin().await?;
        let prev: Option<String> =
            sqlx::query_scalar("SELECT internal_status FROM grievances WHERE id = $1 FOR UPDATE")
                .bind(grievance_id)
                .fetch_optional(&mut *tx)
                .await?;

        let new_str = status_to_str(new_status);
        sqlx::query("UPDATE grievances SET internal_status = $2, updated_at = NOW() WHERE id = $1")
            .bind(grievance_id)
            .bind(&new_str)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            r#"
            INSERT INTO status_events (
                grievance_id, previous_status, new_status, status_scope, source, actor_id, supporting_info
            )
            VALUES ($1, $2, $3, 'internal', $4, $5, $6)
            "#,
        )
        .bind(grievance_id)
        .bind(prev)
        .bind(&new_str)
        .bind(source)
        .bind(actor_id)
        .bind(supporting_info)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn create_escalation_request(
        &self,
        grievance_id: Uuid,
        target_authority_id: Option<&str>,
        reason: &str,
        _actor_id: Uuid,
    ) -> Result<(), RepoError> {
        sqlx::query(
            r#"
            INSERT INTO escalation_requests (grievance_id, target_authority_id, reason, citizen_confirmed_at, status)
            VALUES ($1, $2, $3, NOW(), 'requested')
            "#,
        )
        .bind(grievance_id)
        .bind(target_authority_id)
        .bind(reason)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn add_confirmation(
        &self,
        grievance_id: Uuid,
        user_id: Uuid,
        confirmation_type: &str,
    ) -> Result<usize, RepoError> {
        sqlx::query(
            r#"
            INSERT INTO community_confirmations (grievance_id, user_id, confirmation_type)
            VALUES ($1, $2, $3)
            ON CONFLICT (grievance_id, user_id, confirmation_type) DO NOTHING
            "#,
        )
        .bind(grievance_id)
        .bind(user_id)
        .bind(confirmation_type)
        .execute(&self.pool)
        .await?;

        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM community_confirmations WHERE grievance_id = $1",
        )
        .bind(grievance_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(count as usize)
    }

    async fn add_comment(
        &self,
        grievance_id: Uuid,
        author_user_id: Uuid,
        body: &str,
        moderation_status: &str,
    ) -> Result<CommentRecord, RepoError> {
        let row = sqlx::query(
            r#"
            INSERT INTO comments (grievance_id, author_user_id, body, moderation_status)
            VALUES ($1, $2, $3, $4)
            RETURNING id, grievance_id, author_user_id, body, moderation_status, created_at
            "#,
        )
        .bind(grievance_id)
        .bind(author_user_id)
        .bind(body)
        .bind(moderation_status)
        .fetch_one(&self.pool)
        .await?;

        let id: Uuid = row.get("id");
        let gid: Uuid = row.get("grievance_id");
        let auid: Uuid = row.get("author_user_id");
        let created_at: DateTime<Utc> = row.get("created_at");
        Ok(CommentRecord {
            id: id.to_string(),
            grievance_id: gid.to_string(),
            author_user_id: auid.to_string(),
            body: row.get("body"),
            moderation_status: row.get("moderation_status"),
            created_at: created_at.to_rfc3339(),
        })
    }

    async fn add_moderation_case(
        &self,
        target_type: &str,
        target_id: Uuid,
        reason_code: &str,
    ) -> Result<ModerationCase, RepoError> {
        let row = sqlx::query(
            r#"
            INSERT INTO moderation_cases (target_type, target_id, reason_code, status)
            VALUES ($1, $2, $3, 'open')
            RETURNING id, target_type, target_id, reason_code, status, created_at
            "#,
        )
        .bind(target_type)
        .bind(target_id)
        .bind(reason_code)
        .fetch_one(&self.pool)
        .await?;

        let id: Uuid = row.get("id");
        let tid: Uuid = row.get("target_id");
        let created_at: DateTime<Utc> = row.get("created_at");
        Ok(ModerationCase {
            id: id.to_string(),
            target_type: row.get("target_type"),
            target_id: tid.to_string(),
            reason_code: row.get("reason_code"),
            status: row.get("status"),
            created_at: created_at.to_rfc3339(),
        })
    }

    async fn list_moderation_cases(&self) -> Result<Vec<ModerationCase>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, target_type, target_id, reason_code, status, created_at
             FROM moderation_cases ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let id: Uuid = r.get("id");
                let tid: Uuid = r.get("target_id");
                let created_at: DateTime<Utc> = r.get("created_at");
                ModerationCase {
                    id: id.to_string(),
                    target_type: r.get("target_type"),
                    target_id: tid.to_string(),
                    reason_code: r.get("reason_code"),
                    status: r.get("status"),
                    created_at: created_at.to_rfc3339(),
                }
            })
            .collect())
    }

    async fn add_evidence(&self, input: NewEvidence) -> Result<EvidenceRecord, RepoError> {
        let row = sqlx::query(
            r#"
            INSERT INTO evidence (
                id, grievance_id, uploader_user_id, media_type,
                private_object_key, sha256_hash, filename, mime_type, size_bytes,
                exif_stripped, malware_scan_status, quarantined_reason, scanned_at, storage_backend
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, NOW(), $13)
            RETURNING id, grievance_id, uploader_user_id, filename, mime_type, size_bytes,
                      exif_stripped, malware_scan_status, created_at
            "#,
        )
        .bind(input.id)
        .bind(input.grievance_id)
        .bind(input.uploader_user_id)
        .bind(&input.media_type)
        .bind(&input.private_object_key)
        .bind(&input.sha256_hash)
        .bind(&input.filename)
        .bind(&input.mime_type)
        .bind(input.size_bytes as i64)
        .bind(input.exif_stripped)
        .bind(&input.malware_scan_status)
        .bind(&input.quarantined_reason)
        .bind(&input.storage_backend)
        .fetch_one(&self.pool)
        .await?;

        let id: Uuid = row.get("id");
        let gid: Uuid = row.get("grievance_id");
        let u_uid: Uuid = row.get("uploader_user_id");
        let size_bytes: i64 = row.get("size_bytes");
        let created_at: DateTime<Utc> = row.get("created_at");
        Ok(EvidenceRecord {
            id: id.to_string(),
            grievance_id: gid.to_string(),
            uploader_user_id: u_uid.to_string(),
            filename: row.get("filename"),
            mime_type: row.get("mime_type"),
            size_bytes: size_bytes as usize,
            exif_stripped: row.get("exif_stripped"),
            malware_scan_status: row.get("malware_scan_status"),
            created_at: created_at.to_rfc3339(),
        })
    }

    async fn get_evidence(&self, id: Uuid) -> Result<Option<(EvidenceRecord, String)>, RepoError> {
        let row = sqlx::query(
            r#"
            SELECT id, grievance_id, uploader_user_id, filename, mime_type, size_bytes,
                   exif_stripped, malware_scan_status, private_object_key, created_at
            FROM evidence
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        let ev_id: Uuid = row.get("id");
        let gid: Uuid = row.get("grievance_id");
        let u_uid: Uuid = row.get("uploader_user_id");
        let size_bytes: i64 = row.get("size_bytes");
        let created_at: DateTime<Utc> = row.get("created_at");
        let key: String = row.get("private_object_key");
        Ok(Some((
            EvidenceRecord {
                id: ev_id.to_string(),
                grievance_id: gid.to_string(),
                uploader_user_id: u_uid.to_string(),
                filename: row.get("filename"),
                mime_type: row.get("mime_type"),
                size_bytes: size_bytes as usize,
                exif_stripped: row.get("exif_stripped"),
                malware_scan_status: row.get("malware_scan_status"),
                created_at: created_at.to_rfc3339(),
            },
            key,
        )))
    }

    async fn add_notification(
        &self,
        user_id: Uuid,
        event_type: &str,
        lockscreen_safe_title: &str,
        detail_body: &str,
    ) -> Result<NotificationRecord, RepoError> {
        let payload = json!({
            "lockscreen_safe_title": lockscreen_safe_title,
            "detail_body": detail_body
        });
        let row = sqlx::query(
            r#"
            INSERT INTO notification_deliveries (
                user_id, channel, event_type, payload_redacted, status, read_flag
            )
            VALUES ($1, 'in_app', $2, $3, 'sent', FALSE)
            RETURNING id, user_id, event_type, payload_redacted, read_flag, created_at
            "#,
        )
        .bind(user_id)
        .bind(event_type)
        .bind(&payload)
        .fetch_one(&self.pool)
        .await?;

        let id: Uuid = row.get("id");
        let uid: Uuid = row.get("user_id");
        let p: Value = row.get("payload_redacted");
        let created_at: DateTime<Utc> = row.get("created_at");
        Ok(NotificationRecord {
            id: id.to_string(),
            user_id: uid.to_string(),
            event_type: row.get("event_type"),
            lockscreen_safe_title: p
                .get("lockscreen_safe_title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            detail_body: p
                .get("detail_body")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            read_flag: row.get("read_flag"),
            created_at: created_at.to_rfc3339(),
        })
    }

    async fn list_notifications(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<NotificationRecord>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, user_id, event_type, payload_redacted, read_flag, created_at
             FROM notification_deliveries
             WHERE user_id = $1
             ORDER BY created_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let id: Uuid = r.get("id");
                let uid: Uuid = r.get("user_id");
                let p: Value = r.get("payload_redacted");
                let created_at: DateTime<Utc> = r.get("created_at");
                NotificationRecord {
                    id: id.to_string(),
                    user_id: uid.to_string(),
                    event_type: r.get("event_type"),
                    lockscreen_safe_title: p
                        .get("lockscreen_safe_title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    detail_body: p
                        .get("detail_body")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    read_flag: r.get("read_flag"),
                    created_at: created_at.to_rfc3339(),
                }
            })
            .collect())
    }

    async fn admin_metrics(&self) -> Result<AdminMetrics, RepoError> {
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM grievances")
            .fetch_one(&self.pool)
            .await?;
        let pub_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM grievances WHERE visibility = 'public'")
                .fetch_one(&self.pool)
                .await?;
        let open_mod: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM moderation_cases WHERE status = 'open'")
                .fetch_one(&self.pool)
                .await?;
        Ok(AdminMetrics {
            total_grievances: total as usize,
            public_issues: pub_count as usize,
            private_grievances: (total - pub_count) as usize,
            open_moderation_cases: open_mod as usize,
        })
    }

    async fn record_audit(
        &self,
        actor_user_id: Option<Uuid>,
        actor_role: &str,
        action: &str,
        resource_type: &str,
        resource_id: &str,
        metadata: Value,
    ) -> Result<(), RepoError> {
        sqlx::query(
            r#"
            INSERT INTO audit_events (actor_user_id, actor_role, action, resource_type, resource_id, metadata)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(actor_user_id)
        .bind(actor_role)
        .bind(action)
        .bind(resource_type)
        .bind(resource_id)
        .bind(metadata)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn list_audit_logs(&self) -> Result<Vec<AuditEvent>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, actor_user_id, actor_role, action, resource_type, resource_id, occurred_at
             FROM audit_events ORDER BY occurred_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let id: Uuid = r.get("id");
                let actor: Option<Uuid> = r.get("actor_user_id");
                let occurred_at: DateTime<Utc> = r.get("occurred_at");
                AuditEvent {
                    id: id.to_string(),
                    actor_user_id: actor.map(|u| u.to_string()),
                    actor_role: r.get("actor_role"),
                    action: r.get("action"),
                    resource_type: r.get("resource_type"),
                    resource_id: r.get("resource_id"),
                    occurred_at: occurred_at.to_rfc3339(),
                }
            })
            .collect())
    }
}
