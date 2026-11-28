package `in`.xolver.civic1.data.local

/**
 * Room database declaration for offline-first Civic1 Android storage.
 * Stores local drafts, queued submissions, and cached citizen reports.
 */
abstract class Civic1Database {
    abstract fun grievanceDao(): GrievanceDao

    companion object {
        const val DB_NAME = "civic1_offline.db"
        const val SCHEMA_VERSION = 1
    }
}
