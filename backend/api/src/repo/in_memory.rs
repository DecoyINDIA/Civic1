use super::{
    status_to_str, AdminMetrics, AuditEvent, AuthoritySeed, CategorySeed, CommentRecord,
    EvidenceRecord, GrievanceRecord, ModerationCase, NewEvidence, NewGrievance, NotificationRecord,
    OfficialEmailOutbox, OtpRecord, RateLimitStatus, RepoError, Repository, StatusEventRecord,
    UserRecord,
};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use civic1_domain::{approx_public_coord, GrievanceStatus, Visibility};
use civic1_integrations::AuthorityRecord;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)]
struct InMemorySession {
    user_id: Uuid,
    role: String,
    expires_at: DateTime<Utc>,
    refresh_token_hash: Option<String>,
    refresh_expires_at: Option<DateTime<Utc>>,
    revoked: bool,
}

#[derive(Clone)]
struct InMemoryRateLimit {
    window_start: DateTime<Utc>,
    attempt_count: u32,
    locked_until: Option<DateTime<Utc>>,
}

/// A Level B official email queued by `record_submission_with_official_email`.
#[derive(Debug, Clone)]
pub struct QueuedOfficialEmail {
    pub grievance_id: Uuid,
    pub authority_id: String,
    pub idempotency_key: String,
    pub recipient_email: String,
    pub payload: Value,
}

#[derive(Default)]
struct InMemoryState {
    authorities: HashMap<String, AuthorityRecord>,
    users: HashMap<Uuid, UserRecord>,
    identities: HashMap<(String, String), Uuid>,
    otps: HashMap<String, OtpRecord>,
    sessions: HashMap<String, (Uuid, String, DateTime<Utc>, bool)>,
    session_records: HashMap<Uuid, InMemorySession>,
    refresh_index: HashMap<String, Uuid>,
    rate_limits: HashMap<(String, String), InMemoryRateLimit>,
    grievances: HashMap<Uuid, GrievanceRecord>,
    grievance_idempotency: HashMap<String, Uuid>,
    submission_keys: HashSet<String>,
    timeline: HashMap<Uuid, Vec<StatusEventRecord>>,
    confirmations: HashSet<(Uuid, Uuid, String)>,
    comments: Vec<CommentRecord>,
    moderation_cases: Vec<ModerationCase>,
    evidence: Vec<(EvidenceRecord, String)>,
    evidence_hashes: HashMap<String, String>,
    official_email_outbox: Vec<QueuedOfficialEmail>,
    notifications: Vec<NotificationRecord>,
    audit_logs: Vec<AuditEvent>,
}

pub struct InMemoryRepository {
    state: RwLock<InMemoryState>,
}

impl InMemoryRepository {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(InMemoryState::default()),
        }
    }

    /// Level B official emails queued for the SMTP outbox worker (test inspection).
    pub async fn queued_official_emails(&self) -> Vec<QueuedOfficialEmail> {
        self.state.read().await.official_email_outbox.clone()
    }
}

impl Default for InMemoryRepository {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Repository for InMemoryRepository {
    async fn seed_reference_data(
        &self,
        _categories: &[CategorySeed],
        authorities: &[AuthoritySeed],
    ) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        for auth in authorities {
            st.authorities
                .insert(auth.record.id.clone(), auth.record.clone());
        }
        Ok(())
    }

    async fn get_authority(&self, id: &str) -> Result<Option<AuthorityRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st.authorities.get(id).cloned())
    }

    async fn list_authorities(&self) -> Result<Vec<AuthorityRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st.authorities.values().cloned().collect())
    }

    async fn upsert_otp(
        &self,
        identifier_hash: &str,
        channel: &str,
        code: &str,
        issued_at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        st.otps.insert(
            identifier_hash.to_string(),
            OtpRecord {
                identifier_hash: identifier_hash.to_string(),
                channel: channel.to_string(),
                code: code.to_string(),
                attempts: 0,
                issued_at,
                expires_at,
            },
        );
        Ok(())
    }

    async fn get_otp(&self, identifier_hash: &str) -> Result<Option<OtpRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st.otps.get(identifier_hash).cloned())
    }

    async fn increment_otp_attempts(&self, identifier_hash: &str) -> Result<u32, RepoError> {
        let mut st = self.state.write().await;
        let rec = st
            .otps
            .get_mut(identifier_hash)
            .ok_or_else(|| RepoError::NotFound("otp".to_string()))?;
        rec.attempts += 1;
        Ok(rec.attempts)
    }

    async fn delete_otp(&self, identifier_hash: &str) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        st.otps.remove(identifier_hash);
        Ok(())
    }

    async fn get_or_create_citizen(
        &self,
        provider: &str,
        identifier_hash: &str,
        display_name: &str,
        language: &str,
    ) -> Result<UserRecord, RepoError> {
        let mut st = self.state.write().await;
        let key = (provider.to_string(), identifier_hash.to_string());
        if let Some(uid) = st.identities.get(&key).copied() {
            if let Some(u) = st.users.get(&uid) {
                return Ok(u.clone());
            }
        }
        let uid = Uuid::new_v4();
        let rec = UserRecord {
            id: uid.to_string(),
            display_name: display_name.to_string(),
            preferred_language: language.to_string(),
            role: "citizen".to_string(),
            status: "active".to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        st.identities.insert(key, uid);
        st.users.insert(uid, rec.clone());
        Ok(rec)
    }

    async fn create_session(
        &self,
        token_hash: &str,
        user_id: Uuid,
        role: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        st.sessions.insert(
            token_hash.to_string(),
            (user_id, role.to_string(), expires_at, false),
        );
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
        let mut st = self.state.write().await;
        st.sessions.insert(
            token_hash.to_string(),
            (user_id, role.to_string(), expires_at, false),
        );
        st.session_records.insert(
            session_id,
            InMemorySession {
                user_id,
                role: role.to_string(),
                expires_at,
                refresh_token_hash: Some(refresh_token_hash.to_string()),
                refresh_expires_at: Some(refresh_expires_at),
                revoked: false,
            },
        );
        st.refresh_index
            .insert(refresh_token_hash.to_string(), session_id);
        Ok(())
    }

    async fn get_session_user(
        &self,
        token_hash: &str,
    ) -> Result<Option<(UserRecord, String)>, RepoError> {
        let st = self.state.read().await;
        let Some((uid, role, expires_at, revoked)) = st.sessions.get(token_hash) else {
            return Ok(None);
        };
        if *revoked || Utc::now() >= *expires_at {
            return Ok(None);
        }
        let Some(user) = st.users.get(uid) else {
            return Ok(None);
        };
        Ok(Some((user.clone(), role.clone())))
    }

    async fn get_session_user_by_id(
        &self,
        session_id: Uuid,
    ) -> Result<Option<(UserRecord, String)>, RepoError> {
        let st = self.state.read().await;
        let Some(sess) = st.session_records.get(&session_id) else {
            return Ok(None);
        };
        if sess.revoked || Utc::now() >= sess.expires_at {
            return Ok(None);
        }
        let Some(user) = st.users.get(&sess.user_id) else {
            return Ok(None);
        };
        Ok(Some((user.clone(), sess.role.clone())))
    }

    async fn rotate_refresh_session(
        &self,
        current_refresh_hash: &str,
        new_refresh_hash: &str,
        new_expires_at: DateTime<Utc>,
        new_refresh_expires_at: DateTime<Utc>,
    ) -> Result<Option<(Uuid, UserRecord, String)>, RepoError> {
        let mut st = self.state.write().await;
        let Some(session_id) = st.refresh_index.remove(current_refresh_hash) else {
            return Ok(None);
        };
        let Some(sess) = st.session_records.get_mut(&session_id) else {
            return Ok(None);
        };
        let now = Utc::now();
        if sess.revoked
            || sess
                .refresh_expires_at
                .map(|exp| now >= exp)
                .unwrap_or(true)
        {
            return Ok(None);
        }
        sess.expires_at = new_expires_at;
        sess.refresh_token_hash = Some(new_refresh_hash.to_string());
        sess.refresh_expires_at = Some(new_refresh_expires_at);
        let user_id = sess.user_id;
        let role = sess.role.clone();
        st.refresh_index
            .insert(new_refresh_hash.to_string(), session_id);
        let Some(user) = st.users.get(&user_id).cloned() else {
            return Ok(None);
        };
        Ok(Some((session_id, user, role)))
    }

    async fn revoke_session(&self, session_id: Uuid) -> Result<bool, RepoError> {
        let mut st = self.state.write().await;
        let rt_hash = if let Some(sess) = st.session_records.get_mut(&session_id) {
            if sess.revoked {
                return Ok(false);
            }
            sess.revoked = true;
            sess.refresh_token_hash.take()
        } else {
            return Ok(false);
        };
        if let Some(rt_hash) = rt_hash {
            st.refresh_index.remove(&rt_hash);
        }
        Ok(true)
    }

    async fn check_rate_limit(
        &self,
        scope: &str,
        identifier_hash: &str,
        now: DateTime<Utc>,
        window_seconds: i64,
        max_attempts: u32,
    ) -> Result<RateLimitStatus, RepoError> {
        let st = self.state.read().await;
        let key = (scope.to_string(), identifier_hash.to_string());
        let Some(rec) = st.rate_limits.get(&key) else {
            return Ok(RateLimitStatus {
                allowed: true,
                locked_until: None,
                remaining: max_attempts,
            });
        };
        if let Some(locked_until) = rec.locked_until {
            if now < locked_until {
                return Ok(RateLimitStatus {
                    allowed: false,
                    locked_until: Some(locked_until),
                    remaining: 0,
                });
            }
        }
        if now.signed_duration_since(rec.window_start) >= Duration::seconds(window_seconds) {
            return Ok(RateLimitStatus {
                allowed: true,
                locked_until: None,
                remaining: max_attempts,
            });
        }
        let remaining = max_attempts.saturating_sub(rec.attempt_count);
        Ok(RateLimitStatus {
            allowed: rec.attempt_count < max_attempts,
            locked_until: rec.locked_until,
            remaining,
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
        let mut st = self.state.write().await;
        let key = (scope.to_string(), identifier_hash.to_string());
        let rec = st.rate_limits.entry(key).or_insert(InMemoryRateLimit {
            window_start: now,
            attempt_count: 0,
            locked_until: None,
        });
        if let Some(locked_until) = rec.locked_until {
            if now < locked_until {
                return Ok(RateLimitStatus {
                    allowed: false,
                    locked_until: Some(locked_until),
                    remaining: 0,
                });
            }
            // Lockout expired, reset window
            rec.window_start = now;
            rec.attempt_count = 0;
            rec.locked_until = None;
        }
        if now.signed_duration_since(rec.window_start) >= Duration::seconds(window_seconds) {
            rec.window_start = now;
            rec.attempt_count = 0;
            rec.locked_until = None;
        }
        rec.attempt_count += 1;
        if rec.attempt_count > max_attempts {
            if let Some(lock_secs) = lockout_seconds {
                rec.locked_until = Some(now + Duration::seconds(lock_secs));
            }
            return Ok(RateLimitStatus {
                allowed: false,
                locked_until: rec.locked_until,
                remaining: 0,
            });
        }
        let remaining = max_attempts.saturating_sub(rec.attempt_count);
        Ok(RateLimitStatus {
            allowed: true,
            locked_until: None,
            remaining,
        })
    }

    async fn clear_rate_limit(&self, scope: &str, identifier_hash: &str) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        st.rate_limits
            .remove(&(scope.to_string(), identifier_hash.to_string()));
        Ok(())
    }

    async fn get_user(&self, user_id: Uuid) -> Result<Option<UserRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st.users.get(&user_id).cloned())
    }

    async fn update_user_profile(
        &self,
        user_id: Uuid,
        display_name: Option<String>,
        preferred_language: Option<String>,
    ) -> Result<Option<UserRecord>, RepoError> {
        let mut st = self.state.write().await;
        let Some(user) = st.users.get_mut(&user_id) else {
            return Ok(None);
        };
        if let Some(name) = display_name {
            user.display_name = name;
        }
        if let Some(lang) = preferred_language {
            user.preferred_language = lang;
        }
        Ok(Some(user.clone()))
    }

    async fn delete_user_account(&self, user_id: Uuid) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        if let Some(user) = st.users.get_mut(&user_id) {
            user.display_name = "Deleted User".to_string();
            user.status = "deleted".to_string();
        }
        let uid_str = user_id.to_string();
        for g in st.grievances.values_mut() {
            if g.reporter_user_id == uid_str {
                g.original_description = "[REDACTED_DELETED_USER]".to_string();
                g.public_redacted_description = "[REDACTED_DELETED_USER]".to_string();
                g.latitude = approx_public_coord(g.latitude);
                g.longitude = approx_public_coord(g.longitude);
            }
        }
        for (sid_uid, _, _, revoked) in st.sessions.values_mut() {
            if *sid_uid == user_id {
                *revoked = true;
            }
        }
        for sess in st.session_records.values_mut() {
            if sess.user_id == user_id {
                sess.revoked = true;
            }
        }
        Ok(())
    }

    async fn get_grievance_by_idempotency_key(
        &self,
        key: &str,
    ) -> Result<Option<GrievanceRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st
            .grievance_idempotency
            .get(key)
            .and_then(|id| st.grievances.get(id))
            .cloned())
    }

    async fn create_grievance(&self, input: NewGrievance) -> Result<GrievanceRecord, RepoError> {
        let mut st = self.state.write().await;
        let now = Utc::now().to_rfc3339();
        let rec = GrievanceRecord {
            id: input.id.to_string(),
            civic1_code: input.civic1_code,
            reporter_user_id: input.reporter_user_id.to_string(),
            category_id: input.category_id,
            subcategory_id: input.subcategory_id,
            title: input.title,
            original_description: input.original_description,
            public_redacted_description: input.public_redacted_description,
            visibility: input.visibility,
            internal_status: input.internal_status,
            official_status: None,
            official_reference: None,
            assigned_authority_id: input.assigned_authority_id,
            latitude: input.latitude,
            longitude: input.longitude,
            public_latitude: input.public_latitude,
            public_longitude: input.public_longitude,
            emergency_detected: input.emergency_detected,
            created_at: now.clone(),
        };
        if let Some(key) = input.idempotency_key {
            st.grievance_idempotency.insert(key, input.id);
        }
        st.grievances.insert(input.id, rec.clone());
        st.timeline
            .entry(input.id)
            .or_default()
            .push(StatusEventRecord {
                id: Uuid::new_v4().to_string(),
                grievance_id: rec.id.clone(),
                previous_status: None,
                new_status: status_to_str(input.internal_status),
                status_scope: "internal".to_string(),
                source: "citizen_intake".to_string(),
                actor_id: Some(rec.reporter_user_id.clone()),
                official_reference: None,
                occurred_at: now,
            });
        Ok(rec)
    }

    async fn get_grievance(&self, id: Uuid) -> Result<Option<GrievanceRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st.grievances.get(&id).cloned())
    }

    async fn list_grievances_by_reporter(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<GrievanceRecord>, RepoError> {
        let st = self.state.read().await;
        let uid = user_id.to_string();
        Ok(st
            .grievances
            .values()
            .filter(|g| g.reporter_user_id == uid)
            .cloned()
            .collect())
    }

    async fn list_public_grievances(
        &self,
        category_id: Option<&str>,
    ) -> Result<Vec<GrievanceRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st
            .grievances
            .values()
            .filter(|g| g.visibility == Visibility::Public)
            .filter(|g| category_id.map(|c| c == g.category_id).unwrap_or(true))
            .cloned()
            .collect())
    }

    async fn list_grievance_timeline(
        &self,
        grievance_id: Uuid,
    ) -> Result<Vec<StatusEventRecord>, RepoError> {
        let st = self.state.read().await;
        Ok(st.timeline.get(&grievance_id).cloned().unwrap_or_default())
    }

    async fn record_submission_and_transition(
        &self,
        grievance_id: Uuid,
        _authority_id: &str,
        _adapter_name: &str,
        _capability_level: &str,
        idempotency_key: &str,
        _submission_status: &str,
        new_status: GrievanceStatus,
        actor_id: Uuid,
    ) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        if st.submission_keys.contains(idempotency_key) {
            return Err(RepoError::DuplicateSubmission(idempotency_key.to_string()));
        }
        st.submission_keys.insert(idempotency_key.to_string());
        let prev = st
            .grievances
            .get(&grievance_id)
            .map(|g| status_to_str(g.internal_status));
        if let Some(rec) = st.grievances.get_mut(&grievance_id) {
            rec.internal_status = new_status;
        }
        st.timeline
            .entry(grievance_id)
            .or_default()
            .push(StatusEventRecord {
                id: Uuid::new_v4().to_string(),
                grievance_id: grievance_id.to_string(),
                previous_status: prev,
                new_status: status_to_str(new_status),
                status_scope: "internal".to_string(),
                source: "submission_adapter".to_string(),
                actor_id: Some(actor_id.to_string()),
                official_reference: None,
                occurred_at: Utc::now().to_rfc3339(),
            });
        Ok(())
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
        self.record_submission_and_transition(
            grievance_id,
            authority_id,
            adapter_name,
            "B",
            idempotency_key,
            submission_status,
            new_status,
            actor_id,
        )
        .await?;
        self.state
            .write()
            .await
            .official_email_outbox
            .push(QueuedOfficialEmail {
                grievance_id,
                authority_id: authority_id.to_string(),
                idempotency_key: idempotency_key.to_string(),
                recipient_email: outbox.recipient_email,
                payload: outbox.payload,
            });
        Ok(())
    }

    async fn list_clean_evidence_hashes(
        &self,
        grievance_id: Uuid,
    ) -> Result<Vec<String>, RepoError> {
        let st = self.state.read().await;
        let gid = grievance_id.to_string();
        Ok(st
            .evidence
            .iter()
            .filter(|(rec, _)| rec.grievance_id == gid && rec.malware_scan_status == "clean")
            .filter_map(|(rec, _)| st.evidence_hashes.get(&rec.id).cloned())
            .collect())
    }

    async fn record_official_reference(
        &self,
        grievance_id: Uuid,
        _authority_id: &str,
        official_reference: &str,
        actor_id: Uuid,
    ) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        let prev = st
            .grievances
            .get(&grievance_id)
            .map(|g| status_to_str(g.internal_status));
        if let Some(rec) = st.grievances.get_mut(&grievance_id) {
            rec.internal_status = GrievanceStatus::OfficiallyAcknowledged;
            rec.official_status = Some("officially_acknowledged".to_string());
            rec.official_reference = Some(official_reference.to_string());
        }
        st.timeline
            .entry(grievance_id)
            .or_default()
            .push(StatusEventRecord {
                id: Uuid::new_v4().to_string(),
                grievance_id: grievance_id.to_string(),
                previous_status: prev,
                new_status: status_to_str(GrievanceStatus::OfficiallyAcknowledged),
                status_scope: "official".to_string(),
                source: "citizen_recorded".to_string(),
                actor_id: Some(actor_id.to_string()),
                official_reference: Some(official_reference.to_string()),
                occurred_at: Utc::now().to_rfc3339(),
            });
        Ok(())
    }

    async fn update_grievance_status(
        &self,
        grievance_id: Uuid,
        new_status: GrievanceStatus,
        actor_id: Option<Uuid>,
        source: &str,
        _supporting_info: Value,
    ) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        let prev = st
            .grievances
            .get(&grievance_id)
            .map(|g| status_to_str(g.internal_status));
        if let Some(rec) = st.grievances.get_mut(&grievance_id) {
            rec.internal_status = new_status;
        }
        st.timeline
            .entry(grievance_id)
            .or_default()
            .push(StatusEventRecord {
                id: Uuid::new_v4().to_string(),
                grievance_id: grievance_id.to_string(),
                previous_status: prev,
                new_status: status_to_str(new_status),
                status_scope: "internal".to_string(),
                source: source.to_string(),
                actor_id: actor_id.map(|u| u.to_string()),
                official_reference: None,
                occurred_at: Utc::now().to_rfc3339(),
            });
        Ok(())
    }

    async fn create_escalation_request(
        &self,
        _grievance_id: Uuid,
        _target_authority_id: Option<&str>,
        _reason: &str,
        _actor_id: Uuid,
    ) -> Result<(), RepoError> {
        Ok(())
    }

    async fn add_confirmation(
        &self,
        grievance_id: Uuid,
        user_id: Uuid,
        confirmation_type: &str,
    ) -> Result<usize, RepoError> {
        let mut st = self.state.write().await;
        st.confirmations
            .insert((grievance_id, user_id, confirmation_type.to_string()));
        Ok(st
            .confirmations
            .iter()
            .filter(|(gid, _, _)| *gid == grievance_id)
            .count())
    }

    async fn add_comment(
        &self,
        grievance_id: Uuid,
        author_user_id: Uuid,
        body: &str,
        moderation_status: &str,
    ) -> Result<CommentRecord, RepoError> {
        let mut st = self.state.write().await;
        let rec = CommentRecord {
            id: Uuid::new_v4().to_string(),
            grievance_id: grievance_id.to_string(),
            author_user_id: author_user_id.to_string(),
            body: body.to_string(),
            moderation_status: moderation_status.to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        st.comments.push(rec.clone());
        Ok(rec)
    }

    async fn add_moderation_case(
        &self,
        target_type: &str,
        target_id: Uuid,
        reason_code: &str,
    ) -> Result<ModerationCase, RepoError> {
        let mut st = self.state.write().await;
        let rec = ModerationCase {
            id: Uuid::new_v4().to_string(),
            target_type: target_type.to_string(),
            target_id: target_id.to_string(),
            reason_code: reason_code.to_string(),
            status: "open".to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        st.moderation_cases.push(rec.clone());
        Ok(rec)
    }

    async fn list_moderation_cases(&self) -> Result<Vec<ModerationCase>, RepoError> {
        let st = self.state.read().await;
        Ok(st.moderation_cases.clone())
    }

    async fn add_evidence(&self, input: NewEvidence) -> Result<EvidenceRecord, RepoError> {
        let mut st = self.state.write().await;
        let rec = EvidenceRecord {
            id: input.id.to_string(),
            grievance_id: input.grievance_id.to_string(),
            uploader_user_id: input.uploader_user_id.to_string(),
            filename: input.filename,
            mime_type: input.mime_type,
            size_bytes: input.size_bytes,
            exif_stripped: input.exif_stripped,
            malware_scan_status: input.malware_scan_status,
            created_at: Utc::now().to_rfc3339(),
        };
        st.evidence_hashes
            .insert(rec.id.clone(), input.sha256_hash.clone());
        st.evidence.push((rec.clone(), input.private_object_key));
        Ok(rec)
    }

    async fn get_evidence(&self, id: Uuid) -> Result<Option<(EvidenceRecord, String)>, RepoError> {
        let st = self.state.read().await;
        let id_str = id.to_string();
        Ok(st
            .evidence
            .iter()
            .find(|(rec, _)| rec.id == id_str)
            .cloned())
    }

    async fn add_notification(
        &self,
        user_id: Uuid,
        event_type: &str,
        lockscreen_safe_title: &str,
        detail_body: &str,
    ) -> Result<NotificationRecord, RepoError> {
        let mut st = self.state.write().await;
        let rec = NotificationRecord {
            id: Uuid::new_v4().to_string(),
            user_id: user_id.to_string(),
            event_type: event_type.to_string(),
            lockscreen_safe_title: lockscreen_safe_title.to_string(),
            detail_body: detail_body.to_string(),
            read_flag: false,
            created_at: Utc::now().to_rfc3339(),
        };
        st.notifications.push(rec.clone());
        Ok(rec)
    }

    async fn list_notifications(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<NotificationRecord>, RepoError> {
        let st = self.state.read().await;
        let uid = user_id.to_string();
        Ok(st
            .notifications
            .iter()
            .filter(|n| n.user_id == uid)
            .cloned()
            .collect())
    }

    async fn admin_metrics(&self) -> Result<AdminMetrics, RepoError> {
        let st = self.state.read().await;
        let total = st.grievances.len();
        let pub_count = st
            .grievances
            .values()
            .filter(|g| g.visibility == Visibility::Public)
            .count();
        let open_mod = st
            .moderation_cases
            .iter()
            .filter(|c| c.status == "open")
            .count();
        Ok(AdminMetrics {
            total_grievances: total,
            public_issues: pub_count,
            private_grievances: total - pub_count,
            open_moderation_cases: open_mod,
        })
    }

    async fn record_audit(
        &self,
        actor_user_id: Option<Uuid>,
        actor_role: &str,
        action: &str,
        resource_type: &str,
        resource_id: &str,
        _metadata: Value,
    ) -> Result<(), RepoError> {
        let mut st = self.state.write().await;
        st.audit_logs.push(AuditEvent {
            id: Uuid::new_v4().to_string(),
            actor_user_id: actor_user_id.map(|u| u.to_string()),
            actor_role: actor_role.to_string(),
            action: action.to_string(),
            resource_type: resource_type.to_string(),
            resource_id: resource_id.to_string(),
            occurred_at: Utc::now().to_rfc3339(),
        });
        Ok(())
    }

    async fn list_audit_logs(&self) -> Result<Vec<AuditEvent>, RepoError> {
        let st = self.state.read().await;
        Ok(st.audit_logs.clone())
    }
}
