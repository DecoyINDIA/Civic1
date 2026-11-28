package `in`.xolver.civic1.data.local

import androidx.room.Entity
import androidx.room.PrimaryKey

/**
 * Offline-first Room entity for citizen grievance drafts and synchronized records.
 * Clearly distinguishes LOCAL_DRAFT / QUEUED_UPLOAD from OFFICIALLY_ACKNOWLEDGED.
 */
@Entity(tableName = "grievances")
data class GrievanceEntity(
    @PrimaryKey val localId: String,
    val serverId: String?,
    val civic1Code: String?,
    val officialReference: String?,
    val title: String,
    val description: String,
    val categoryId: String,
    val subcategoryId: String,
    val authorityName: String?,
    val capabilityLevel: String?,
    val latitude: Double,
    val longitude: Double,
    val visibility: String, // "public" or "private"
    val internalStatus: String,
    val syncState: String, // "LOCAL_DRAFT", "QUEUED_UPLOAD", "SYNCED", "SYNC_FAILED"
    val trustLabel: String, // e.g. "CITIZEN_REPORTED", "OFFICIALLY_ACKNOWLEDGED", "CITIZEN_VERIFIED_RESOLUTION"
    val lastError: String?,
    val updatedAtEpochMs: Long,
)
