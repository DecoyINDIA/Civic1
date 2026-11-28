package `in`.xolver.civic1.data.repository

import `in`.xolver.civic1.data.local.GrievanceDao
import `in`.xolver.civic1.data.local.GrievanceEntity
import `in`.xolver.civic1.data.remote.Civic1ApiService
import java.util.UUID

/**
 * Offline-first repository coordinating local Room drafts with idempotent API synchronization.
 * Never fabricates official acknowledgement status.
 */
class GrievanceRepository(
    private val dao: GrievanceDao,
    private val api: Civic1ApiService,
) {
    suspend fun saveOfflineDraft(
        title: String,
        description: String,
        categoryId: String,
        subcategoryId: String,
        latitude: Double,
        longitude: Double,
        visibility: String,
    ): GrievanceEntity {
        val draft = GrievanceEntity(
            localId = UUID.randomUUID().toString(),
            serverId = null,
            civic1Code = null,
            officialReference = null,
            title = title,
            description = description,
            categoryId = categoryId,
            subcategoryId = subcategoryId,
            latitude = latitude,
            longitude = longitude,
            visibility = visibility,
            internalStatus = "draft",
            syncState = "LOCAL_DRAFT",
            updatedAtEpochMs = System.currentTimeMillis(),
        )
        dao.upsert(draft)
        return draft
    }

    suspend fun syncPendingQueue(): Int {
        val pending = dao.getPendingSyncQueue()
        var syncedCount = 0
        for (item in pending) {
            val idemKey = "android-sync-${item.localId}"
            val response = api.createGrievance(
                payload = mapOf(
                    "title" to item.title,
                    "description" to item.description,
                    "latitude" to item.latitude,
                    "longitude" to item.longitude,
                    "visibility" to item.visibility,
                ),
                idempotencyKey = idemKey,
            )
            val serverId = response["id"]?.toString() ?: continue
            val code = response["civic1_code"]?.toString() ?: ""
            val status = response["internal_status"]?.toString() ?: "ready_for_submission"
            dao.markSynced(item.localId, serverId, code, status)
            syncedCount++
        }
        return syncedCount
    }
}
