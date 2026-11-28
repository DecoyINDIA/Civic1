package `in`.xolver.civic1.data.local

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

/**
 * Room DAO for offline-first grievance draft storage & durable sync queue.
 * Clearly separates LOCAL_DRAFT / QUEUED_UPLOAD from OFFICIALLY_ACKNOWLEDGED.
 */
@Dao
interface GrievanceDao {
    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(entity: GrievanceEntity)

    @Query("SELECT * FROM grievances ORDER BY updatedAtEpochMs DESC")
    fun observeAllDraftsAndReports(): Flow<List<GrievanceEntity>>

    @Query("SELECT * FROM grievances ORDER BY updatedAtEpochMs DESC")
    suspend fun getAllDraftsAndReports(): List<GrievanceEntity>

    @Query("SELECT * FROM grievances WHERE syncState IN ('QUEUED_UPLOAD', 'SYNC_FAILED') ORDER BY updatedAtEpochMs ASC")
    suspend fun getPendingSyncQueue(): List<GrievanceEntity>

    @Query("SELECT * FROM grievances WHERE localId = :localId LIMIT 1")
    suspend fun getByLocalId(localId: String): GrievanceEntity?

    @Query(
        "UPDATE grievances SET serverId = :serverId, civic1Code = :civic1Code, " +
            "internalStatus = :status, syncState = 'SYNCED', lastError = NULL, updatedAtEpochMs = :updatedAt " +
            "WHERE localId = :localId"
    )
    suspend fun markSynced(
        localId: String,
        serverId: String,
        civic1Code: String,
        status: String,
        updatedAt: Long = System.currentTimeMillis(),
    )

    @Query(
        "UPDATE grievances SET syncState = 'SYNC_FAILED', lastError = :errorMessage, updatedAtEpochMs = :updatedAt " +
            "WHERE localId = :localId"
    )
    suspend fun markSyncFailed(
        localId: String,
        errorMessage: String,
        updatedAt: Long = System.currentTimeMillis(),
    )

    @Query(
        "UPDATE grievances SET officialReference = :officialRef, trustLabel = 'OFFICIALLY_ACKNOWLEDGED', " +
            "updatedAtEpochMs = :updatedAt WHERE localId = :localId"
    )
    suspend fun recordOfficialReference(
        localId: String,
        officialRef: String,
        updatedAt: Long = System.currentTimeMillis(),
    )

    @Query(
        "UPDATE grievances SET internalStatus = :status, trustLabel = :trustLabel, updatedAtEpochMs = :updatedAt " +
            "WHERE localId = :localId"
    )
    suspend fun updateResolutionVerification(
        localId: String,
        status: String,
        trustLabel: String,
        updatedAt: Long = System.currentTimeMillis(),
    )

    @Query("DELETE FROM grievances WHERE localId = :localId")
    suspend fun deleteLocalDraft(localId: String)
}
