package `in`.xolver.civic1.ui.components

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import `in`.xolver.civic1.ui.theme.Civic1Colors
import java.io.File

/**
 * CameraX evidence capture card for citizen reports.
 * Falls back gracefully when camera hardware is unavailable (e.g., emulators or unit/UI tests).
 */
@Composable
fun CameraCaptureCard(
    evidencePhotoPath: String?,
    onPhotoCaptured: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val hasCameraHardware = remember(context) {
        runCatching {
            context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)
        }.getOrDefault(false)
    }
    var hasCameraPermission by remember(context) {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    var showPreview by remember { mutableStateOf(false) }
    var cameraError by remember { mutableStateOf<String?>(null) }
    var imageCapture by remember { mutableStateOf<ImageCapture?>(null) }

    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasCameraPermission = granted
        if (granted) {
            showPreview = true
            cameraError = null
        } else {
            cameraError = "Camera permission denied. You can still submit a report without a photo."
        }
    }

    Card(
        modifier = modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = "Photo Evidence (Optional)",
                style = MaterialTheme.typography.titleSmall,
            )

            if (evidencePhotoPath != null) {
                val fileName = remember(evidencePhotoPath) { File(evidencePhotoPath).name }
                Text(
                    text = "Attached: $fileName",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.primary,
                )
                OutlinedButton(
                    onClick = { onPhotoCaptured(null) },
                    modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                ) {
                    Text("Remove Photo")
                }
            } else if (!hasCameraHardware) {
                Text(
                    text = "Camera hardware unavailable on this device/test environment. You may proceed without a photo.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else if (showPreview && hasCameraPermission) {
                val previewView = remember { PreviewView(context) }

                DisposableEffect(lifecycleOwner) {
                    val cameraProviderFuture = ProcessCameraProvider.getInstance(context)
                    val executor = ContextCompat.getMainExecutor(context)
                    cameraProviderFuture.addListener(
                        {
                            runCatching {
                                val provider = cameraProviderFuture.get()
                                val preview = Preview.Builder().build().also {
                                    it.surfaceProvider = previewView.surfaceProvider
                                }
                                val capture = ImageCapture.Builder()
                                    .setCaptureMode(ImageCapture.CAPTURE_MODE_MINIMIZE_LATENCY)
                                    .build()
                                provider.unbindAll()
                                provider.bindToLifecycle(
                                    lifecycleOwner,
                                    CameraSelector.DEFAULT_BACK_CAMERA,
                                    preview,
                                    capture,
                                )
                                imageCapture = capture
                            }.onFailure { err ->
                                cameraError = "Camera preview unavailable: ${err.message ?: "unknown error"}"
                                showPreview = false
                            }
                        },
                        executor,
                    )
                    onDispose {
                        runCatching { cameraProviderFuture.get().unbindAll() }
                    }
                }

                AndroidView(
                    factory = { previewView },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(180.dp),
                )

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = {
                            val capture = imageCapture ?: return@Button
                            val outputFile = File(
                                context.cacheDir,
                                "civic1_evidence_${System.currentTimeMillis()}.jpg",
                            )
                            val options = ImageCapture.OutputFileOptions.Builder(outputFile).build()
                            capture.takePicture(
                                options,
                                ContextCompat.getMainExecutor(context),
                                object : ImageCapture.OnImageSavedCallback {
                                    override fun onImageSaved(outputFileResults: ImageCapture.OutputFileResults) {
                                        onPhotoCaptured(outputFile.absolutePath)
                                        showPreview = false
                                    }

                                    override fun onError(exception: ImageCaptureException) {
                                        cameraError = "Capture failed: ${exception.message ?: "try again"}"
                                        showPreview = false
                                    }
                                },
                            )
                        },
                        modifier = Modifier
                            .weight(1f)
                            .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                    ) {
                        Text("Capture Photo")
                    }
                    OutlinedButton(
                        onClick = { showPreview = false },
                        modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                    ) {
                        Text("Cancel")
                    }
                }
            } else {
                OutlinedButton(
                    onClick = {
                        if (hasCameraPermission) {
                            showPreview = true
                        } else {
                            permissionLauncher.launch(Manifest.permission.CAMERA)
                        }
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                ) {
                    Text(if (hasCameraPermission) "Open CameraX Evidence Capture" else "Enable Camera to Attach Photo")
                }
            }

            cameraError?.let { msg ->
                Text(
                    text = msg,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
    }
}
