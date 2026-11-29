package `in`.xolver.civic1.data.location

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.LocationManager
import androidx.core.content.ContextCompat

data class PilotCoordinates(
    val latitude: Double,
    val longitude: Double,
    val sourceLabel: String,
)

/**
 * Provides device coordinates when location permission and provider are available,
 * returning null otherwise so callers can fall back to the Bhubaneswar pilot center.
 */
interface LocationProvider {
    fun hasLocationPermission(): Boolean
    suspend fun getCurrentCoordinates(): PilotCoordinates?
}

class AndroidLocationProvider(
    private val context: Context,
) : LocationProvider {

    override fun hasLocationPermission(): Boolean {
        val fine = ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.ACCESS_FINE_LOCATION,
        ) == PackageManager.PERMISSION_GRANTED
        val coarse = ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.ACCESS_COARSE_LOCATION,
        ) == PackageManager.PERMISSION_GRANTED
        return fine || coarse
    }

    @SuppressLint("MissingPermission")
    override suspend fun getCurrentCoordinates(): PilotCoordinates? {
        if (!hasLocationPermission()) return null
        val manager = context.getSystemService(Context.LOCATION_SERVICE) as? LocationManager
            ?: return null
        val providers = listOf(
            LocationManager.GPS_PROVIDER,
            LocationManager.NETWORK_PROVIDER,
            LocationManager.PASSIVE_PROVIDER,
        )
        for (provider in providers) {
            val enabled = runCatching { manager.isProviderEnabled(provider) }.getOrDefault(false)
            if (!enabled) continue
            val loc = runCatching { manager.getLastKnownLocation(provider) }.getOrNull()
            if (loc != null) {
                return PilotCoordinates(
                    latitude = loc.latitude,
                    longitude = loc.longitude,
                    sourceLabel = "GPS ($provider)",
                )
            }
        }
        return null
    }
}
