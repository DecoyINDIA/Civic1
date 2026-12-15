-- Civic1 Migration 0006: align submission_attempts.status with every adapter outcome.
-- Level D (manual procedure) and Level E (unsupported) adapters report
-- 'manual_packet_ready' / 'unsupported'; the original CHECK rejected them.
-- Level B submissions are recorded as 'queued' until the SMTP outbox worker
-- marks them 'delivered_unacknowledged' (or 'failed' after dead-lettering).

ALTER TABLE submission_attempts DROP CONSTRAINT IF EXISTS submission_attempts_status_check;
ALTER TABLE submission_attempts ADD CONSTRAINT submission_attempts_status_check
    CHECK (status IN (
        'queued',
        'in_flight',
        'delivered_unacknowledged',
        'acknowledged',
        'assisted_ready',
        'manual_packet_ready',
        'unsupported',
        'failed'
    ));
