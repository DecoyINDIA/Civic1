package `in`.xolver.civic1.di

import android.content.Context
import com.google.gson.Gson
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.qualifiers.ApplicationContext
import dagger.hilt.components.SingletonComponent
import `in`.xolver.civic1.BuildConfig
import `in`.xolver.civic1.data.local.Civic1Database
import `in`.xolver.civic1.data.local.GrievanceDao
import `in`.xolver.civic1.data.location.AndroidLocationProvider
import `in`.xolver.civic1.data.location.LocationProvider
import `in`.xolver.civic1.data.remote.Civic1ApiService
import `in`.xolver.civic1.data.remote.OkHttpCivic1ApiService
import `in`.xolver.civic1.data.repository.GrievanceRepository
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit
import javax.inject.Singleton

/**
 * Hilt singleton module wiring database, networking, location, and repository dependencies.
 */
@Module
@InstallIn(SingletonComponent::class)
object AppModule {

    @Provides
    @Singleton
    fun provideGson(): Gson = Gson()

    @Provides
    @Singleton
    fun provideOkHttpClient(): OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(15, TimeUnit.SECONDS)
        .build()

    @Provides
    @Singleton
    fun provideCivic1ApiService(
        client: OkHttpClient,
        gson: Gson,
    ): Civic1ApiService = OkHttpCivic1ApiService(
        baseUrl = BuildConfig.API_BASE_URL,
        client = client,
        gson = gson,
    )

    @Provides
    @Singleton
    fun provideCivic1Database(
        @ApplicationContext context: Context,
    ): Civic1Database = Civic1Database.getInstance(context)

    @Provides
    @Singleton
    fun provideGrievanceDao(database: Civic1Database): GrievanceDao = database.grievanceDao()

    @Provides
    @Singleton
    fun provideGrievanceRepository(
        dao: GrievanceDao,
        api: Civic1ApiService,
    ): GrievanceRepository = GrievanceRepository(dao, api)

    @Provides
    @Singleton
    fun provideLocationProvider(
        @ApplicationContext context: Context,
    ): LocationProvider = AndroidLocationProvider(context)
}
