package `in`.xolver.civic1

import `in`.xolver.civic1.data.local.GrievanceDao
import `in`.xolver.civic1.data.local.GrievanceEntity
import `in`.xolver.civic1.data.location.LocationProvider
import `in`.xolver.civic1.data.location.PilotCoordinates
import `in`.xolver.civic1.data.remote.Civic1ApiService
import `in`.xolver.civic1.data.repository.GrievanceRepository
import `in`.xolver.civic1.ui.components.BhubaneswarPilotBounds
import `in`.xolver.civic1.ui.viewmodel.ReportViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

private class FakeGrievanceDao : GrievanceDao {
    private val items = linkedMapOf<String, GrievanceEntity>()
    private val flow = MutableStateFlow<List<GrievanceEntity>>(emptyList())

    private fun emit() {
        flow.value = items.values.sortedByDescending { it.updatedAtEpochMs }
    }

    override suspend fun upsert(entity: GrievanceEntity) {
        items[entity.localId] = entity
        emit()
    }

    override fun observeAllDraftsAndReports(): Flow<List<GrievanceEntity>> = flow

    override suspend fun getAllDraftsAndReports(): List<GrievanceEntity> =
        items.values.sortedByDescending { it.updatedAtEpochMs }

    override suspend fun getPendingSyncQueue(): List<GrievanceEntity> =
        items.values.filter { it.syncState == "QUEUED_UPLOAD" || it.syncState == "SYNC_FAILED" }

    override suspend fun getByLocalId(localId: String): GrievanceEntity? = items[localId]

    override suspend fun markSynced(
        localId: String,
        serverId: String,
        civic1Code: String,
        status: String,
        updatedAt: Long,
    ) {
        val current = items[localId] ?: return
        items[localId] = current.copy(
            serverId = serverId,
            civic1Code = civic1Code,
            internalStatus = status,
            syncState = "SYNCED",
            lastError = null,
            updatedAtEpochMs = updatedAt,
        )
        emit()
    }

    override suspend fun markSyncFailed(localId: String, errorMessage: String, updatedAt: Long) {
        val current = items[localId] ?: return
        items[localId] = current.copy(
            syncState = "SYNC_FAILED",
            lastError = errorMessage,
            updatedAtEpochMs = updatedAt,
        )
        emit()
    }

    override suspend fun recordOfficialReference(localId: String, officialRef: String, updatedAt: Long) {
        val current = items[localId] ?: return
        items[localId] = current.copy(
            officialReference = officialRef,
            trustLabel = "OFFICIALLY_ACKNOWLEDGED",
            updatedAtEpochMs = updatedAt,
        )
        emit()
    }

    override suspend fun updateResolutionVerification(
        localId: String,
        status: String,
        trustLabel: String,
        updatedAt: Long,
    ) {
        val current = items[localId] ?: return
        items[localId] = current.copy(
            internalStatus = status,
            trustLabel = trustLabel,
            updatedAtEpochMs = updatedAt,
        )
        emit()
    }

    override suspend fun deleteLocalDraft(localId: String) {
        items.remove(localId)
        emit()
    }
}

private class FakeCivic1ApiService(var failCreate: Boolean = false) : Civic1ApiService {
    override fun setAuthToken(token: String?) {}
    override suspend fun health(): Map<String, Any> = mapOf("status" to "ok")
    override suspend fun requestOtp(identifier: String, channel: String): Map<String, Any> = emptyMap()
    override suspend fun verifyOtp(identifier: String, code: String, displayName: String, language: String): Map<String, Any> = emptyMap()
    override suspend fun classify(description: String, language: String): Map<String, Any> = emptyMap()
    override suspend fun resolveJurisdiction(lat: Double, lon: Double, categoryId: String, subcategoryId: String, description: String, addressHint: String): Map<String, Any> = emptyMap()
    override suspend fun createGrievance(payload: Map<String, Any>, idempotencyKey: String): Map<String, Any> {
        if (failCreate) throw IOException("Network offline")
        return mapOf("id" to "srv-123", "civic1_code" to "C1-BBSR-0001", "internal_status" to "draft")
    }
    override suspend fun confirmSubmit(grievanceId: String, idempotencyKey: String): Map<String, Any> =
        mapOf("internal_status" to "ready_for_submission")
    override suspend fun recordOfficialReference(grievanceId: String, officialReference: String): Map<String, Any> = emptyMap()
    override suspend fun verifyResolution(grievanceId: String, confirmedResolved: Boolean, notes: String): Map<String, Any> = emptyMap()
    override suspend fun listMyGrievances(): List<Map<String, Any>> = emptyList()
    override suspend fun listPublicIssues(categoryId: String?): List<Map<String, Any>> = emptyList()
    override suspend fun confirmPublicIssue(issueId: String, confirmationType: String): Map<String, Any> = emptyMap()
    override suspend fun exportUserData(): Map<String, Any> = emptyMap()
    override suspend fun deleteAccount(): Map<String, Any> = emptyMap()
}

private class FakeLocationProvider(
    var coordinates: PilotCoordinates? = null,
    var permitted: Boolean = true,
) : LocationProvider {
    override fun hasLocationPermission(): Boolean = permitted
    override suspend fun getCurrentCoordinates(): PilotCoordinates? = coordinates
}

class ReportViewModelTest {
    private fun createViewModel(
        dao: GrievanceDao = FakeGrievanceDao(),
        api: Civic1ApiService = FakeCivic1ApiService(),
        locationProvider: LocationProvider = FakeLocationProvider(),
    ): ReportViewModel = ReportViewModel(GrievanceRepository(dao, api), locationProvider)

    @Test
    fun blocksSubmissionWithoutExplicitConfirmationAndDetectsEmergency() {
        val vm = createViewModel()
        vm.updateDescription("Live wire", "Sparking exposed wire near Patia pole")
        assertTrue(vm.state.isEmergency)
        assertEquals("112 / 108 / 1912", vm.state.emergencyHelplines)
        assertFalse(vm.canSubmit())

        vm.setCitizenConfirmation(true)
        assertTrue(vm.canSubmit())
    }

    @Test
    fun detectsSensitivePhoneNumberWarning() {
        val vm = createViewModel()
        vm.updateDescription("Garbage dump", "Call me on 9876543210 near Saheed Nagar")
        assertTrue(vm.state.hasSensitiveInfoWarning)
    }

    @Test
    fun offlineDraftQueuesAndSyncsIdempotently() = runTest {
        val dao = FakeGrievanceDao()
        val api = FakeCivic1ApiService(failCreate = false)
        val repo = GrievanceRepository(dao, api)
        val vm = ReportViewModel(repo, FakeLocationProvider())

        vm.updateDescription("Pothole", "Deep pothole near KIIT Square")
        vm.setCitizenConfirmation(true)
        val localId = vm.saveDraft(queueForUpload = true)
        assertNotNull(localId)

        val synced = repo.syncPendingQueue()
        assertEquals(1, synced)

        val stored = dao.getByLocalId(localId!!)
        assertEquals("SYNCED", stored?.syncState)
        assertEquals("C1-BBSR-0001", stored?.civic1Code)
        assertEquals("ready_for_submission", stored?.internalStatus)
    }

    @Test
    fun failedSyncSurfacesRecoverableErrorWithoutDiscardingDraft() = runTest {
        val dao = FakeGrievanceDao()
        val api = FakeCivic1ApiService(failCreate = true)
        val repo = GrievanceRepository(dao, api)

        val draft = repo.saveOfflineDraft(
            title = "Water leak",
            description = "Pipe burst at Rasulgarh",
            categoryId = "water_drainage",
            subcategoryId = "water_leakage",
            authorityName = "WATCO",
            capabilityLevel = "C",
            latitude = 20.29,
            longitude = 85.86,
            visibility = "public",
            queueForUpload = true,
        )

        val synced = repo.syncPendingQueue()
        assertEquals(0, synced)

        val failed = dao.getByLocalId(draft.localId)
        assertEquals("SYNC_FAILED", failed?.syncState)
        assertEquals("Network offline", failed?.lastError)
    }

    @Test
    fun citizenVerificationUpdatesTrustLabel() = runTest {
        val dao = FakeGrievanceDao()
        val api = FakeCivic1ApiService()
        val repo = GrievanceRepository(dao, api)

        val draft = repo.saveOfflineDraft(
            title = "Streetlight out",
            description = "Dark stretch at Jaydev Vihar",
            categoryId = "streetlights",
            subcategoryId = "non_functional_light",
            authorityName = "BMC",
            capabilityLevel = "C",
            latitude = 20.30,
            longitude = 85.82,
            visibility = "public",
        )

        repo.verifyResolution(draft.localId, confirmedResolved = true)
        val verified = dao.getByLocalId(draft.localId)
        assertEquals("closed", verified?.internalStatus)
        assertEquals("CITIZEN_VERIFIED_RESOLUTION", verified?.trustLabel)
    }

    @Test
    fun locationRefreshUpdatesCoordinatesAndFallsBackGracefully() = runTest {
        val locationProvider = FakeLocationProvider(
            coordinates = PilotCoordinates(20.3555, 85.8190, "GPS (gps)"),
        )
        val vm = createViewModel(locationProvider = locationProvider)
        assertTrue(vm.refreshCurrentLocation())
        assertEquals(20.3555, vm.state.latitude ?: 0.0, 0.0001)
        assertEquals(85.8190, vm.state.longitude ?: 0.0, 0.0001)
        assertEquals("GPS (gps)", vm.state.locationSource)

        locationProvider.coordinates = null
        assertFalse(vm.refreshCurrentLocation())
        assertTrue(vm.state.locationSource.contains("Fallback"))
    }

    @Test
    fun evidencePhotoPathUpdatesAndPilotBoundsWork() {
        val vm = createViewModel()
        vm.updateEvidencePhoto("/tmp/civic1_evidence_1.jpg")
        assertEquals("/tmp/civic1_evidence_1.jpg", vm.state.evidencePhotoPath)
        vm.updateEvidencePhoto(null)
        assertEquals(null, vm.state.evidencePhotoPath)

        assertTrue(BhubaneswarPilotBounds.contains(20.2961, 85.8245))
        assertFalse(BhubaneswarPilotBounds.contains(28.6139, 77.2090))
        assertTrue(BuildConfig.API_BASE_URL.startsWith("http"))
    }
}
