package `in`.xolver.civic1.data.remote

import com.google.gson.Gson
import com.google.gson.reflect.TypeToken
import `in`.xolver.civic1.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.net.URLEncoder
import java.util.concurrent.TimeUnit

/**
 * Canonical API v1 client contract matching packages/contracts/openapi.yaml.
 */
interface Civic1ApiService {
    fun setAuthToken(token: String?)
    suspend fun health(): Map<String, Any>
    suspend fun requestOtp(identifier: String, channel: String = "phone_otp"): Map<String, Any>
    suspend fun verifyOtp(identifier: String, code: String, displayName: String, language: String): Map<String, Any>
    suspend fun classify(description: String, language: String): Map<String, Any>
    suspend fun resolveJurisdiction(
        lat: Double,
        lon: Double,
        categoryId: String,
        subcategoryId: String,
        description: String,
        addressHint: String = "",
    ): Map<String, Any>

    suspend fun createGrievance(payload: Map<String, Any>, idempotencyKey: String): Map<String, Any>
    suspend fun confirmSubmit(grievanceId: String, idempotencyKey: String): Map<String, Any>
    suspend fun recordOfficialReference(grievanceId: String, officialReference: String): Map<String, Any>
    suspend fun verifyResolution(grievanceId: String, confirmedResolved: Boolean, notes: String): Map<String, Any>
    suspend fun listMyGrievances(): List<Map<String, Any>>
    suspend fun listPublicIssues(categoryId: String? = null): List<Map<String, Any>>
    suspend fun confirmPublicIssue(issueId: String, confirmationType: String = "still_exists"): Map<String, Any>
    suspend fun exportUserData(): Map<String, Any>
    suspend fun deleteAccount(): Map<String, Any>
}

class OkHttpCivic1ApiService(
    private val baseUrl: String = DEFAULT_BASE_URL,
    private val client: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(15, TimeUnit.SECONDS)
        .build(),
    private val gson: Gson = Gson(),
) : Civic1ApiService {

    @Volatile
    private var authToken: String? = null

    private val jsonMediaType = "application/json; charset=utf-8".toMediaType()
    private val mapType = object : TypeToken<Map<String, Any>>() {}.type

    override fun setAuthToken(token: String?) {
        authToken = token
    }

    override suspend fun health(): Map<String, Any> = get("/v1/health")

    override suspend fun requestOtp(identifier: String, channel: String): Map<String, Any> =
        post("/v1/auth/otp/request", mapOf("identifier" to identifier, "channel" to channel))

    override suspend fun verifyOtp(
        identifier: String,
        code: String,
        displayName: String,
        language: String,
    ): Map<String, Any> = post(
        "/v1/auth/otp/verify",
        mapOf(
            "identifier" to identifier,
            "code" to code,
            "display_name" to displayName,
            "language" to language,
        ),
    )

    override suspend fun classify(description: String, language: String): Map<String, Any> =
        post("/v1/classify", mapOf("description" to description, "language" to language))

    override suspend fun resolveJurisdiction(
        lat: Double,
        lon: Double,
        categoryId: String,
        subcategoryId: String,
        description: String,
        addressHint: String,
    ): Map<String, Any> = post(
        "/v1/jurisdictions/resolve",
        mapOf(
            "latitude" to lat,
            "longitude" to lon,
            "category_id" to categoryId,
            "subcategory_id" to subcategoryId,
            "description" to description,
            "address_hint" to addressHint,
        ),
    )

    override suspend fun createGrievance(payload: Map<String, Any>, idempotencyKey: String): Map<String, Any> =
        post("/v1/grievances", payload, mapOf("Idempotency-Key" to idempotencyKey))

    override suspend fun confirmSubmit(grievanceId: String, idempotencyKey: String): Map<String, Any> =
        post("/v1/grievances/$grievanceId/confirm-submit", emptyMap(), mapOf("Idempotency-Key" to idempotencyKey))

    override suspend fun recordOfficialReference(grievanceId: String, officialReference: String): Map<String, Any> =
        post("/v1/grievances/$grievanceId/official-reference", mapOf("official_reference" to officialReference))

    override suspend fun verifyResolution(
        grievanceId: String,
        confirmedResolved: Boolean,
        notes: String,
    ): Map<String, Any> = post(
        "/v1/grievances/$grievanceId/verify-resolution",
        mapOf("confirmed_resolved" to confirmedResolved, "notes" to notes),
    )

    @Suppress("UNCHECKED_CAST")
    override suspend fun listMyGrievances(): List<Map<String, Any>> {
        val resp = get("/v1/grievances")
        return (resp["grievances"] as? List<Map<String, Any>>) ?: emptyList()
    }

    @Suppress("UNCHECKED_CAST")
    override suspend fun listPublicIssues(categoryId: String?): List<Map<String, Any>> {
        val query = if (!categoryId.isNullOrBlank()) {
            "?category_id=${URLEncoder.encode(categoryId, "UTF-8")}"
        } else {
            ""
        }
        val resp = get("/v1/public/issues$query")
        return (resp["issues"] as? List<Map<String, Any>>) ?: emptyList()
    }

    override suspend fun confirmPublicIssue(issueId: String, confirmationType: String): Map<String, Any> =
        post("/v1/public/issues/$issueId/confirm", mapOf("confirmation_type" to confirmationType))

    override suspend fun exportUserData(): Map<String, Any> =
        post("/v1/profile/export", emptyMap())

    override suspend fun deleteAccount(): Map<String, Any> =
        post("/v1/profile/delete", emptyMap())

    private suspend fun get(path: String): Map<String, Any> = withContext(Dispatchers.IO) {
        val builder = Request.Builder().url("$baseUrl$path").get()
        authToken?.let { builder.header("Authorization", "Bearer $it") }
        execute(builder.build())
    }

    private suspend fun post(
        path: String,
        body: Map<String, Any>,
        extraHeaders: Map<String, String> = emptyMap(),
    ): Map<String, Any> = withContext(Dispatchers.IO) {
        val json = gson.toJson(body)
        val builder = Request.Builder()
            .url("$baseUrl$path")
            .post(json.toRequestBody(jsonMediaType))
        authToken?.let { builder.header("Authorization", "Bearer $it") }
        extraHeaders.forEach { (k, v) -> builder.header(k, v) }
        execute(builder.build())
    }

    private fun execute(request: Request): Map<String, Any> {
        client.newCall(request).execute().use { response ->
            val raw = response.body?.string().orEmpty()
            if (!response.isSuccessful) {
                throw IOException("HTTP ${response.code}: $raw")
            }
            if (raw.isBlank()) return emptyMap()
            return gson.fromJson(raw, mapType) ?: emptyMap()
        }
    }

    companion object {
        // Configured per build flavor (local, staging, prod)
        val DEFAULT_BASE_URL: String = BuildConfig.API_BASE_URL
    }
}
