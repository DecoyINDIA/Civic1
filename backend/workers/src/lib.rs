/// Bounded retry policy for PostgreSQL-backed transactional outbox workers.
pub const MAX_SUBMISSION_RETRIES: u32 = 5;

pub fn next_backoff_seconds(attempt: u32) -> Option<u64> {
    if attempt >= MAX_SUBMISSION_RETRIES {
        None
    } else {
        Some(30u64 * 2u64.pow(attempt))
    }
}
