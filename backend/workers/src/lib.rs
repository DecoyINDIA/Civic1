/// Bounded retry policy for PostgreSQL-backed transactional outbox workers.
pub const MAX_SUBMISSION_RETRIES: u32 = 5;

pub fn next_backoff_seconds(attempt: u32) -> Option<u64> {
    if attempt >= MAX_SUBMISSION_RETRIES {
        None
    } else {
        Some(30u64 * 2u64.pow(attempt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_is_bounded_and_exponential() {
        assert_eq!(next_backoff_seconds(0), Some(30));
        assert_eq!(next_backoff_seconds(1), Some(60));
        assert_eq!(next_backoff_seconds(4), Some(480));
        assert_eq!(next_backoff_seconds(5), None);
    }
}
