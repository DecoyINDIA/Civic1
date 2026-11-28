package `in`.xolver.civic1.data.repository

import `in`.xolver.civic1.data.local.GrievanceDao
import `in`.xolver.civic1.data.local.GrievanceEntity
import `in`.xolver.civic1.data.remote.Civic1ApiService
import kotlinx.coroutines.flow.Flow
import java.util.UUID

data class ClassificationAndRoutingPreview(
    val categoryId: String,
    val subcategoryId: String,
    val authorityName: String,
    val capabilityLevel: String,
    val inPilotCoverage: Boolean,
    val uncertaintyDisclosure: String,
    val isEmergency: Boolean,
    val emergencyHelplines: String?,
)

/**
 * Offline-first repository coordinating local Room drafts with idempotent API synchronization.
 * Never fabricates official acknowledgement status.
 */
class GrievanceRepository(
    private val dao: GrievanceDao,
    private val api: Civic1ApiService,
) {
    fun observeAllReports(): Flow<List<GrievanceEntity>> = dao.observeAllDraftsAndReports()

    suspend fun getAllReports(): List<GrievanceEntity> = dao.getAllDraftsAndReports()

    suspend fun saveOfflineDraft(
        title: String,
        description: String,
        categoryId: String,
        subcategoryId: String,
        authorityName: String?,
        capabilityLevel: String?,
        latitude: Double,
        longitude: Double,
        visibility: String,
        queueForUpload: Boolean = false,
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
            authorityName = authorityName,
            capabilityLevel = capabilityLevel,
            latitude = latitude,
            longitude = longitude,
            visibility = visibility,
            internalStatus = if (queueForUpload) "queued_offline" else "draft",
            syncState = if (queueForUpload) "QUEUED_UPLOAD" else "LOCAL_DRAFT",
            trustLabel = "CITIZEN_REPORTED",
            lastError = null,
            updatedAtEpochMs = System.currentTimeMillis(),
        )
        dao.upsert(draft)
        return draft
    }

    suspend fun queueExistingDraft(localId: String) {
        val existing = dao.getByLocalId(localId) ?: return
        dao.upsert(
            existing.copy(
                internalStatus = "queued_offline",
                syncState = "QUEUED_UPLOAD",
                lastError = null,
                updatedAtEpochMs = System.currentTimeMillis(),
            ),
        )
    }

    suspend fun deleteDraft(localId: String) {
        dao.deleteLocalDraft(localId)
    }

    suspend fun recordOfficialReference(localId: String, officialRef: String) {
        val existing = dao.getByLocalId(localId) ?: return
        val serverId = existing.serverId
        if (!serverId.isNullOrBlank()) {
            runCatching { api.recordOfficialReference(serverId, officialRef) }
        }
        dao.recordOfficialReference(localId, officialRef.trim())
    }

    suspend fun verifyResolution(localId: String, confirmedResolved: Boolean, notes: String = "") {
        val existing = dao.getByLocalId(localId) ?: return
        val serverId = existing.serverId
        if (!serverId.isNullOrBlank()) {
            runCatching { api.verifyResolution(serverId, confirmedResolved, notes) }
        }
        val status = if (confirmedResolved) "closed" else "reopened_by_citizen"
        val trust = if (confirmedResolved) "CITIZEN_VERIFIED_RESOLUTION" else "CITIZEN_REPORTED"
        dao.updateResolutionVerification(localId, status, trust)
    }

    suspend fun syncPendingQueue(): Int {
        val pending = dao.getPendingSyncQueue()
        var syncedCount = 0
        for (item in pending) {
            try {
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
                val serverId = response["id"]?.toString()
                    ?: throw IllegalStateException("Missing server grievance id")
                val code = response["civic1_code"]?.toString().orEmpty()
                val confirmResp = api.confirmSubmit(serverId, "android-confirm-${item.localId}")
                val status = confirmResp["internal_status"]?.toString()
                    ?: response["internal_status"]?.toString()
                    ?: "ready_for_submission"
                dao.markSynced(item.localId, serverId, code, status)
                syncedCount++
            } catch (ex: Exception) {
                dao.markSyncFailed(item.localId, ex.message ?: "Sync failed")
            }
        }
        return syncedCount
    }

    @Suppress("UNCHECKED_CAST")
    suspend fun classifyAndResolve(
        description: String,
        language: String,
        latitude: Double,
        longitude: Double,
        addressHint: String,
    ): ClassificationAndRoutingPreview {
        return try {
            val classified = api.classify(description, language)
            val categoryId = classified["category_id"]?.toString() ?: "roads_potholes"
            val subcategoryId = classified["subcategory_id"]?.toString() ?: "pothole"
            val emergencyMap = classified["emergency"] as? Map<String, Any>
            val isEmergency = emergencyMap?.get("is_emergency") == true
            val helplines = emergencyMap?.get("recommended_helplines")?.toString()

            val resolved = api.resolveJurisdiction(latitude, longitude, categoryId, subcategoryId, description, addressHint)
            val primary = resolved["primary_authority"] as? Map<String, Any>
            ClassificationAndRoutingPreview(
                categoryId = categoryId,
                subcategoryId = subcategoryId,
                authorityName = primary?.get("official_name")?.toString() ?: "Bhubaneswar Municipal Corporation (BMC)",
                capabilityLevel = primary?.get("submission_capability_level")?.toString() ?: "C",
                inPilotCoverage = resolved["in_pilot_coverage"] as? Boolean ?: true,
                uncertaintyDisclosure = resolved["uncertainty_disclosure"]?.toString()
                    ?: "Routing uses Bhubaneswar pilot boundary & keyword matching; confirm authority before submission.",
                isEmergency = isEmergency,
                emergencyHelplines = helplines,
            )
        } catch (_: Exception) {
            offlineHeuristicPreview(description, latitude, longitude)
        }
    }

    suspend fun listPublicIssues(categoryId: String? = null): List<Map<String, Any>> =
        api.listPublicIssues(categoryId)

    suspend fun confirmPublicIssue(issueId: String): Map<String, Any> =
        api.confirmPublicIssue(issueId)

    private fun offlineHeuristicPreview(
        description: String,
        latitude: Double,
        longitude: Double,
    ): ClassificationAndRoutingPreview {
        val lower = description.lowercase()
        val isEmergency = listOf("live wire", "exposed wire", "sparking", "collapse", "ambulance", "fire", "flood")
            .any { it in lower }
        val (cat, sub, auth, level) = when {
            listOf("wire", "power", "electricity", "transformer", "outage").any { it in lower } ->
                listOf("electricity_power", "power_hazard", "TPCODL (TP Central Odisha Distribution Ltd.)", "C")
            listOf("garbage", "waste", "trash", "dump").any { it in lower } ->
                listOf("solid_waste", "garbage_collection", "Bhubaneswar Municipal Corporation (BMC)", "C")
            listOf("water", "pipe", "leak", "drain", "sewer").any { it in lower } ->
                listOf("water_drainage", "water_leakage", "WATCO / BMC Drainage Division", "C")
            listOf("streetlight", "lamp", "dark").any { it in lower } ->
                listOf("streetlights", "non_functional_light", "Bhubaneswar Municipal Corporation (BMC)", "C")
            else ->
                listOf("roads_potholes", "pothole", "Bhubaneswar Municipal Corporation (BMC)", "C")
        }
        val inBhubaneswar = latitude in 20.15..20.42 && longitude in 85.70..85.95
        return ClassificationAndRoutingPreview(
            categoryId = cat,
            subcategoryId = sub,
            authorityName = auth,
            capabilityLevel = level,
            inPilotCoverage = inBhubaneswar,
            uncertaintyDisclosure = if (inBhubaneswar) {
                "Offline pilot heuristic for Bhubaneswar, Odisha. Will re-verify with server on sync."
            } else {
                "Coordinates appear outside Bhubaneswar pilot bounds; verify local authority before submission."
            },
            isEmergency = isEmergency,
            emergencyHelplines = if (isEmergency) "112 / 108 / 1912" else null,
        )
    }
}
