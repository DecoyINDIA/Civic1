-- Civic1 Migration 0003: Auth Hardening (Refresh Tokens, Revocation, Rate Limiting)
-- Extends 0002_auth_sessions_and_api_support.sql for JWT session tracking,
-- refresh token rotation, and DB-backed OTP/login rate limiting and lockouts.

ALTER TABLE auth_sessions
    ADD COLUMN IF NOT EXISTS session_id UUID,
    ADD COLUMN IF NOT EXISTS refresh_token_hash CHAR(64),
    ADD COLUMN IF NOT EXISTS refresh_expires_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS last_refreshed_at TIMESTAMPTZ;

CREATE UNIQUE INDEX IF NOT EXISTS idx_auth_sessions_session_id
    ON auth_sessions(session_id)
    WHERE session_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_auth_sessions_refresh_hash
    ON auth_sessions(refresh_token_hash)
    WHERE refresh_token_hash IS NOT NULL;

CREATE TABLE IF NOT EXISTS auth_rate_limits (
    scope VARCHAR(32) NOT NULL,
    identifier_hash CHAR(64) NOT NULL,
    window_start TIMESTAMPTZ NOT NULL,
    attempt_count INTEGER NOT NULL DEFAULT 0,
    locked_until TIMESTAMPTZ,
    PRIMARY KEY (scope, identifier_hash)
);

CREATE INDEX IF NOT EXISTS idx_auth_rate_limits_locked_until
    ON auth_rate_limits(locked_until)
    WHERE locked_until IS NOT NULL;
