package `in`.xolver.civic1.data.local

/**
 * Room DAO contract for offline-first grievance draft storage & durable sync queue.
 * Clearly separates LOCAL_DRAFT / QUEUED_UPLOAD from OFFICIALLY_ACKNOWLEDGED.
 */
interface GrievanceDao {
    suspend fun upsert(entity: GrievanceEntity)
    suspend fun getAllDraftsAndReports(): List<GrievanceEntity>
    suspend fun getPendingSyncQueue(): List<GrievanceEntity>
    suspend fun markSynced(localId: String, serverId: String, civic1Code: String, status: String)
    suspend fun deleteLocalDraft(localId: String)
}
