-- Civic1 Initial Normalized Schema (PostgreSQL 16 + PostGIS)
-- Covers all 26 core domain entities required by CIVIC1-MASTER-001 Section 42.

CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
CREATE EXTENSION IF NOT EXISTS "postgis";

-- 1. Users
CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    display_name TEXT,
    preferred_language VARCHAR(10) NOT NULL DEFAULT 'en',
    role VARCHAR(32) NOT NULL DEFAULT 'citizen' CHECK (role IN ('citizen', 'moderator', 'registry_admin', 'super_admin')),
    status VARCHAR(24) NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended', 'pending_deletion', 'deleted')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 2. User Identities (Phone / Email / Google / Passkey; NO Aadhaar required)
CREATE TABLE user_identities (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(32) NOT NULL CHECK (provider IN ('phone_otp', 'email_otp', 'google', 'passkey')),
    provider_subject_hash TEXT NOT NULL,
    verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (provider, provider_subject_hash)
);

-- 3. Consent Records (DPDP Act 2023 purpose-specific consent)
CREATE TABLE consent_records (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    purpose VARCHAR(64) NOT NULL,
    policy_version VARCHAR(32) NOT NULL,
    granted BOOLEAN NOT NULL,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    revoked_at TIMESTAMPTZ
);

-- 4. Categories (Extensible without app release)
CREATE TABLE categories (
    id VARCHAR(64) PRIMARY KEY,
    parent_id VARCHAR(64) REFERENCES categories(id),
    name_json JSONB NOT NULL,
    default_visibility VARCHAR(16) NOT NULL CHECK (default_visibility IN ('public', 'private')),
    emergency_flag BOOLEAN NOT NULL DEFAULT FALSE,
    pilot_supported BOOLEAN NOT NULL DEFAULT FALSE,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 5. Authorities (Government Authority Registry)
CREATE TABLE authorities (
    id VARCHAR(64) PRIMARY KEY,
    official_name TEXT NOT NULL,
    alternative_names JSONB NOT NULL DEFAULT '[]'::jsonb,
    government_level VARCHAR(48) NOT NULL,
    parent_authority_id VARCHAR(64),
    state VARCHAR(64) NOT NULL,
    district VARCHAR(128),
    municipality VARCHAR(128),
    ward_or_local_jurisdiction TEXT,
    official_website TEXT,
    official_grievance_portal TEXT,
    submission_capability_level CHAR(1) NOT NULL CHECK (submission_capability_level IN ('A', 'B', 'C', 'D', 'E')),
    verification_source TEXT NOT NULL,
    last_verified_at DATE NOT NULL,
    operational_status VARCHAR(24) NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 6. Authority Jurisdictions (PostGIS geometries)
CREATE TABLE authority_jurisdictions (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    authority_id VARCHAR(64) NOT NULL REFERENCES authorities(id) ON DELETE CASCADE,
    jurisdiction_type VARCHAR(32) NOT NULL,
    boundary_geom GEOMETRY(Geometry, 4326),
    dataset_version VARCHAR(32) NOT NULL,
    priority INTEGER NOT NULL DEFAULT 100
);
CREATE INDEX idx_authority_jurisdictions_geom ON authority_jurisdictions USING GIST (boundary_geom);

-- 7. Authority Contact Channels
CREATE TABLE authority_contact_channels (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    authority_id VARCHAR(64) NOT NULL REFERENCES authorities(id) ON DELETE CASCADE,
    channel_type VARCHAR(32) NOT NULL CHECK (channel_type IN ('api', 'official_email', 'portal_url', 'helpline', 'postal')),
    channel_value TEXT NOT NULL,
    verified BOOLEAN NOT NULL DEFAULT TRUE,
    verification_source TEXT NOT NULL,
    last_verified_at DATE NOT NULL
);

-- 8. Integration Capabilities
CREATE TABLE integration_capabilities (
    authority_id VARCHAR(64) PRIMARY KEY REFERENCES authorities(id) ON DELETE CASCADE,
    supports_direct_api BOOLEAN NOT NULL DEFAULT FALSE,
    supports_official_email BOOLEAN NOT NULL DEFAULT FALSE,
    supports_assisted_portal BOOLEAN NOT NULL DEFAULT FALSE,
    supports_status_sync BOOLEAN NOT NULL DEFAULT FALSE,
    supports_escalation_api BOOLEAN NOT NULL DEFAULT FALSE,
    authorization_status VARCHAR(32) NOT NULL DEFAULT 'not_authorized',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 9. Grievances (Strict internal vs official status & public/private visibility)
CREATE TABLE grievances (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    civic1_code VARCHAR(32) NOT NULL UNIQUE,
    reporter_user_id UUID NOT NULL REFERENCES users(id),
    category_id VARCHAR(64) NOT NULL REFERENCES categories(id),
    subcategory_id VARCHAR(64),
    title TEXT NOT NULL,
    original_description TEXT NOT NULL,
    original_language VARCHAR(10) NOT NULL DEFAULT 'en',
    structured_description TEXT,
    translated_description TEXT,
    visibility VARCHAR(16) NOT NULL CHECK (visibility IN ('public', 'private')),
    internal_status VARCHAR(40) NOT NULL,
    official_status VARCHAR(40),
    assigned_authority_id VARCHAR(64) REFERENCES authorities(id),
    classification_confidence NUMERIC(4,3),
    jurisdiction_confidence NUMERIC(4,3),
    emergency_detected BOOLEAN NOT NULL DEFAULT FALSE,
    citizen_confirmed_at TIMESTAMPTZ,
    idempotency_key VARCHAR(128) UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_grievances_reporter ON grievances(reporter_user_id);
CREATE INDEX idx_grievances_visibility_status ON grievances(visibility, internal_status);

-- 10. Grievance Locations (Exact private location vs rounded public display location)
CREATE TABLE grievance_locations (
    grievance_id UUID PRIMARY KEY REFERENCES grievances(id) ON DELETE CASCADE,
    exact_geom GEOMETRY(Point, 4326) NOT NULL,
    public_approx_geom GEOMETRY(Point, 4326),
    formatted_address TEXT,
    state VARCHAR(64),
    district VARCHAR(128),
    city VARCHAR(128),
    ward VARCHAR(64),
    road_class VARCHAR(32)
);
CREATE INDEX idx_grievance_locations_public_geom ON grievance_locations USING GIST (public_approx_geom);

-- 11. Evidence (Original private + redacted public copy)
CREATE TABLE evidence (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    uploader_user_id UUID NOT NULL REFERENCES users(id),
    media_type VARCHAR(24) NOT NULL CHECK (media_type IN ('image', 'video', 'audio', 'document')),
    private_object_key TEXT NOT NULL,
    public_redacted_object_key TEXT,
    sha256_hash CHAR(64) NOT NULL,
    exif_stripped BOOLEAN NOT NULL DEFAULT FALSE,
    pii_redaction_status VARCHAR(24) NOT NULL DEFAULT 'pending',
    malware_scan_status VARCHAR(24) NOT NULL DEFAULT 'pending',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 12. Submission Attempts (Transactional outbox & bounded retries)
CREATE TABLE submission_attempts (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    authority_id VARCHAR(64) NOT NULL REFERENCES authorities(id),
    adapter_name VARCHAR(64) NOT NULL,
    capability_level CHAR(1) NOT NULL,
    idempotency_key VARCHAR(128) NOT NULL UNIQUE,
    attempt_number INTEGER NOT NULL DEFAULT 1 CHECK (attempt_number <= 5),
    status VARCHAR(32) NOT NULL CHECK (status IN ('queued', 'in_flight', 'delivered_unacknowledged', 'acknowledged', 'assisted_ready', 'failed')),
    normalized_error_code VARCHAR(64),
    error_detail TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ
);

-- 13. Official Grievance References
CREATE TABLE official_grievance_references (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    authority_id VARCHAR(64) NOT NULL REFERENCES authorities(id),
    official_reference_number TEXT NOT NULL,
    source VARCHAR(32) NOT NULL CHECK (source IN ('authorized_api', 'official_email_reply', 'citizen_recorded')),
    verified BOOLEAN NOT NULL DEFAULT FALSE,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 14. Status Events (Immutable auditable state machine log)
CREATE TABLE status_events (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    previous_status VARCHAR(40),
    new_status VARCHAR(40) NOT NULL,
    status_scope VARCHAR(16) NOT NULL CHECK (status_scope IN ('internal', 'official')),
    source VARCHAR(40) NOT NULL,
    actor_id UUID,
    supporting_info JSONB NOT NULL DEFAULT '{}'::jsonb,
    official_reference TEXT,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_status_events_grievance ON status_events(grievance_id, occurred_at);

-- 15. Escalation Requests
CREATE TABLE escalation_requests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    target_authority_id VARCHAR(64) REFERENCES authorities(id),
    reason TEXT NOT NULL,
    citizen_confirmed_at TIMESTAMPTZ NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'requested',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 16. Community Confirmations (Public issues only)
CREATE TABLE community_confirmations (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    confirmation_type VARCHAR(24) NOT NULL CHECK (confirmation_type IN ('still_exists', 'follow', 'verified_resolved', 'disputed_resolution')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (grievance_id, user_id, confirmation_type)
);

-- 17. Comments (Moderated public discussions)
CREATE TABLE comments (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    author_user_id UUID NOT NULL REFERENCES users(id),
    body TEXT NOT NULL,
    moderation_status VARCHAR(24) NOT NULL DEFAULT 'pending' CHECK (moderation_status IN ('pending', 'approved', 'rejected', 'flagged')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 18. Moderation Cases
CREATE TABLE moderation_cases (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    target_type VARCHAR(24) NOT NULL CHECK (target_type IN ('grievance', 'comment', 'evidence', 'user')),
    target_id UUID NOT NULL,
    reason_code VARCHAR(48) NOT NULL,
    status VARCHAR(24) NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'in_review', 'resolved_removed', 'resolved_kept', 'appealed')),
    reviewer_user_id UUID REFERENCES users(id),
    resolution_notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 19. Resolution Evidence
CREATE TABLE resolution_evidence (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    submitted_by_role VARCHAR(24) NOT NULL CHECK (submitted_by_role IN ('citizen', 'authority', 'community')),
    submitter_user_id UUID REFERENCES users(id),
    evidence_id UUID REFERENCES evidence(id),
    summary TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 20. Notification Subscriptions
CREATE TABLE notification_subscriptions (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel VARCHAR(16) NOT NULL CHECK (channel IN ('push', 'in_app', 'email', 'sms')),
    event_type VARCHAR(48) NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    hide_sensitive_on_lockscreen BOOLEAN NOT NULL DEFAULT TRUE,
    UNIQUE (user_id, channel, event_type)
);

-- 21. Notification Deliveries
CREATE TABLE notification_deliveries (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    channel VARCHAR(16) NOT NULL,
    event_type VARCHAR(48) NOT NULL,
    payload_redacted JSONB NOT NULL,
    status VARCHAR(24) NOT NULL CHECK (status IN ('queued', 'sent', 'failed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 22. Audit Events (Immutable security & admin log)
CREATE TABLE audit_events (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    actor_user_id UUID,
    actor_role VARCHAR(32) NOT NULL,
    action VARCHAR(64) NOT NULL,
    resource_type VARCHAR(48) NOT NULL,
    resource_id TEXT NOT NULL,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 23. Data Deletion Requests (DPDP compliance)
CREATE TABLE data_deletion_requests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id),
    status VARCHAR(24) NOT NULL DEFAULT 'requested' CHECK (status IN ('requested', 'in_progress', 'completed', 'rejected_legal_hold')),
    requested_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ
);

-- 24. Integration Health Records
CREATE TABLE integration_health_records (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    authority_id VARCHAR(64) NOT NULL REFERENCES authorities(id),
    adapter_name VARCHAR(64) NOT NULL,
    status VARCHAR(24) NOT NULL CHECK (status IN ('healthy', 'degraded', 'down', 'circuit_open')),
    latency_ms INTEGER,
    checked_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 25. Feature Flags
CREATE TABLE feature_flags (
    key VARCHAR(64) PRIMARY KEY,
    enabled BOOLEAN NOT NULL DEFAULT FALSE,
    rollout_scope JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 26. Subscription Records (Optional ethical B2C convenience tier; never paywalls core reporting)
CREATE TABLE subscription_records (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    plan_code VARCHAR(32) NOT NULL,
    status VARCHAR(24) NOT NULL CHECK (status IN ('active', 'expired', 'cancelled')),
    started_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);
