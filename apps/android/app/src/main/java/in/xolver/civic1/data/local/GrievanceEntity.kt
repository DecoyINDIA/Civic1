package `in`.xolver.civic1.data.local

/**
 * Offline-first Room entity for citizen grievance drafts and synchronized records.
 * Clearly distinguishes local_draft / queued_offline from officially_acknowledged.
 */
data class GrievanceEntity(
    val localId: String,
    val serverId: String?,
    val civic1Code: String?,
    val officialReference: String?,
    val title: String,
    val description: String,
    val categoryId: String,
    val subcategoryId: String,
    val latitude: Double,
    val longitude: Double,
    val visibility: String, // "public" or "private"
    val internalStatus: String,
    val syncState: String, // "LOCAL_DRAFT", "QUEUED_UPLOAD", "SYNCED", "SYNC_FAILED"
    val updatedAtEpochMs: Long,
)
