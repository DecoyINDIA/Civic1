package `in`.xolver.civic1.data.remote

/**
 * Canonical API v1 client contract matching packages/contracts/openapi.yaml.
 */
interface Civic1ApiService {
    suspend fun classify(description: String, language: String): Map<String, Any>
    suspend fun resolveJurisdiction(lat: Double, lon: Double, categoryId: String, subcategoryId: String, description: String): Map<String, Any>
    suspend fun createGrievance(payload: Map<String, Any>, idempotencyKey: String): Map<String, Any>
    suspend fun confirmSubmit(grievanceId: String, idempotencyKey: String): Map<String, Any>
    suspend fun listPublicIssues(categoryId: String?): List<Map<String, Any>>
    suspend fun exportUserData(): Map<String, Any>
    suspend fun deleteAccount(): Map<String, Any>
}
