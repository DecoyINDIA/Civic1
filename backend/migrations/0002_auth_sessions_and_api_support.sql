-- Civic1 Migration 0002: Auth OTPs, Sessions, and API Persistence Support
-- Extends 0001_initial_schema.sql for runtime persistence of OTP challenges,
-- bearer sessions, evidence metadata, comment moderation states, and notifications.

CREATE TABLE IF NOT EXISTS otp_challenges (
    identifier_hash CHAR(64) PRIMARY KEY,
    channel VARCHAR(32) NOT NULL,
    code TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    issued_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS auth_sessions (
    token_hash CHAR(64) PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role VARCHAR(32) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ
);
CREATE INDEX IF NOT EXISTS idx_auth_sessions_user ON auth_sessions(user_id);

ALTER TABLE grievances
    ADD COLUMN IF NOT EXISTS public_redacted_description TEXT;

ALTER TABLE comments DROP CONSTRAINT IF EXISTS comments_moderation_status_check;
ALTER TABLE comments ADD CONSTRAINT comments_moderation_status_check
    CHECK (moderation_status IN ('pending', 'approved', 'rejected', 'flagged', 'published', 'held_for_moderation'));

ALTER TABLE evidence
    ADD COLUMN IF NOT EXISTS filename TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS mime_type VARCHAR(128) NOT NULL DEFAULT 'application/octet-stream',
    ADD COLUMN IF NOT EXISTS size_bytes BIGINT NOT NULL DEFAULT 0;

ALTER TABLE notification_deliveries
    ADD COLUMN IF NOT EXISTS read_flag BOOLEAN NOT NULL DEFAULT FALSE;
