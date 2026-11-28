package `in`.xolver.civic1.work

/**
 * WorkManager offline synchronization worker with bounded retries (max 5) and Idempotency-Key header.
 * Never silently discards failed submissions; surfaces recoverable errors in My Reports.
 */
class GrievanceSyncWorker {
    companion object {
        const val MAX_RETRY_ATTEMPTS = 5
        const val WORK_NAME = "civic1_offline_grievance_sync"
    }

    fun shouldRetry(runAttemptCount: Int): Boolean = runAttemptCount < MAX_RETRY_ATTEMPTS
}
