package `in`.xolver.civic1.work

import android.content.Context
import androidx.hilt.work.HiltWorker
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import dagger.assisted.Assisted
import dagger.assisted.AssistedInject
import `in`.xolver.civic1.data.local.GrievanceDao
import `in`.xolver.civic1.data.repository.GrievanceRepository
import java.util.concurrent.TimeUnit

/**
 * WorkManager offline synchronization worker with bounded retries (max 5) and Idempotency-Key header.
 * Injected via HiltWorker and wired to the real Civic1ApiService through GrievanceRepository.
 * Never silently discards failed submissions; surfaces recoverable errors in My Reports.
 */
@HiltWorker
class GrievanceSyncWorker @AssistedInject constructor(
    @Assisted appContext: Context,
    @Assisted workerParams: WorkerParameters,
    private val repository: GrievanceRepository,
    private val dao: GrievanceDao,
) : CoroutineWorker(appContext, workerParams) {

    override suspend fun doWork(): Result {
        return try {
            repository.syncPendingQueue()
            val remaining = dao.getPendingSyncQueue()
            if (remaining.isEmpty()) {
                Result.success()
            } else if (shouldRetry(runAttemptCount)) {
                Result.retry()
            } else {
                Result.failure()
            }
        } catch (_: Exception) {
            if (shouldRetry(runAttemptCount)) Result.retry() else Result.failure()
        }
    }

    fun shouldRetry(runAttemptCount: Int): Boolean = runAttemptCount < MAX_RETRY_ATTEMPTS

    companion object {
        const val MAX_RETRY_ATTEMPTS = 5
        const val WORK_NAME = "civic1_offline_grievance_sync"

        fun enqueueOneTimeSync(context: Context) {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(NetworkType.CONNECTED)
                .build()
            val request = OneTimeWorkRequestBuilder<GrievanceSyncWorker>()
                .setConstraints(constraints)
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
                .build()
            WorkManager.getInstance(context).enqueueUniqueWork(
                WORK_NAME,
                ExistingWorkPolicy.KEEP,
                request,
            )
        }
    }
}
