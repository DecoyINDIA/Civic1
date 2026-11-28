package `in`.xolver.civic1.data.local

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase

/**
 * Room database declaration for offline-first Civic1 Android storage.
 * Stores local drafts, queued submissions, and cached citizen reports.
 */
@Database(
    entities = [GrievanceEntity::class],
    version = Civic1Database.SCHEMA_VERSION,
    exportSchema = false,
)
abstract class Civic1Database : RoomDatabase() {
    abstract fun grievanceDao(): GrievanceDao

    companion object {
        const val DB_NAME = "civic1_offline.db"
        const val SCHEMA_VERSION = 1

        @Volatile
        private var instance: Civic1Database? = null

        fun getInstance(context: Context): Civic1Database {
            return instance ?: synchronized(this) {
                instance ?: Room.databaseBuilder(
                    context.applicationContext,
                    Civic1Database::class.java,
                    DB_NAME,
                ).build().also { instance = it }
            }
        }
    }
}
