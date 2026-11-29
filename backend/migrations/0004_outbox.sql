-- Civic1 Migration 0004: Transactional Outbox for Level B Official Email & Submission Dispatch
-- Supports idempotency, bounded retries (max_attempts = 5), exponential backoff via next_retry_at,
-- circuit-breaker deferral, and dead-letter transition.

CREATE TABLE IF NOT EXISTS outbox_items (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    grievance_id UUID NOT NULL REFERENCES grievances(id) ON DELETE CASCADE,
    authority_id VARCHAR(64) NOT NULL REFERENCES authorities(id),
    capability_level CHAR(1) NOT NULL CHECK (capability_level IN ('A', 'B', 'C', 'D', 'E')),
    channel VARCHAR(32) NOT NULL DEFAULT 'official_email' CHECK (channel IN ('official_email', 'assisted_portal', 'manual_packet')),
    idempotency_key VARCHAR(128) NOT NULL UNIQUE,
    recipient_email TEXT,
    payload JSONB NOT NULL,
    status VARCHAR(24) NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'in_flight', 'delivered', 'dead_letter')),
    retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
    max_attempts INTEGER NOT NULL DEFAULT 5 CHECK (max_attempts > 0 AND max_attempts <= 5),
    next_retry_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_attempt_at TIMESTAMPTZ,
    delivered_at TIMESTAMPTZ,
    error_detail TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_outbox_items_pending_due
    ON outbox_items(status, next_retry_at)
    WHERE status = 'pending';

CREATE INDEX IF NOT EXISTS idx_outbox_items_grievance
    ON outbox_items(grievance_id);

CREATE INDEX IF NOT EXISTS idx_outbox_items_authority
    ON outbox_items(authority_id, status);
