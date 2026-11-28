package `in`.xolver.civic1.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import `in`.xolver.civic1.data.remote.Civic1ApiService
import `in`.xolver.civic1.ui.components.IndependentPlatformBanner
import `in`.xolver.civic1.ui.localization.Civic1Language
import `in`.xolver.civic1.ui.localization.Civic1Strings
import `in`.xolver.civic1.ui.theme.Civic1Colors
import kotlinx.coroutines.launch

@Composable
fun ProfileScreen(
    strings: Civic1Strings,
    currentLanguage: Civic1Language,
    onSelectLanguage: (Civic1Language) -> Unit,
    apiService: Civic1ApiService,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var identifier by remember { mutableStateOf("") }
    var otpCode by remember { mutableStateOf("") }
    var displayName by remember { mutableStateOf("") }
    var authStatus by remember { mutableStateOf("Not signed in (offline drafts still work)") }
    var dpdpStatus by remember { mutableStateOf<String?>(null) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text(
            text = strings.navProfile,
            style = MaterialTheme.typography.headlineSmall,
            modifier = Modifier.semantics { heading() },
        )

        IndependentPlatformBanner(
            disclosureText = strings.independentDisclosure,
            pilotBadge = strings.pilotCoverageBadge,
        )

        Text(
            text = "Language / भाषा / ଭାଷା",
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.semantics { heading() },
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Civic1Language.entries.forEach { lang ->
                FilterChip(
                    selected = currentLanguage == lang,
                    onClick = { onSelectLanguage(lang) },
                    label = { Text(lang.nativeLabel) },
                    modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                )
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Citizen Sign-In (OTP — No Aadhaar Required)",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = authStatus,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedTextField(
                    value = identifier,
                    onValueChange = { identifier = it },
                    label = { Text("Phone or Email") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = displayName,
                    onValueChange = { displayName = it },
                    label = { Text("Display Name (optional)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        onClick = {
                            scope.launch {
                                authStatus = runCatching {
                                    apiService.requestOtp(identifier.trim())
                                    "OTP requested for $identifier."
                                }.getOrElse { "OTP request failed: ${it.message}" }
                            }
                        },
                        enabled = identifier.isNotBlank(),
                        modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                    ) {
                        Text("Send OTP")
                    }
                }
                OutlinedTextField(
                    value = otpCode,
                    onValueChange = { otpCode = it },
                    label = { Text("6-digit OTP") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = {
                        scope.launch {
                            authStatus = runCatching {
                                val res = apiService.verifyOtp(
                                    identifier = identifier.trim(),
                                    code = otpCode.trim(),
                                    displayName = displayName.ifBlank { "Citizen" },
                                    language = currentLanguage.code,
                                )
                                val token = res["access_token"]?.toString()
                                apiService.setAuthToken(token)
                                "Signed in successfully."
                            }.getOrElse { "Verification failed: ${it.message}" }
                        }
                    },
                    enabled = identifier.isNotBlank() && otpCode.isNotBlank(),
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                ) {
                    Text("Verify OTP")
                }
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("DPDP Privacy & Data Rights", style = MaterialTheme.typography.titleMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        onClick = {
                            scope.launch {
                                dpdpStatus = runCatching {
                                    apiService.exportUserData()
                                    "Personal data export generated."
                                }.getOrElse { "Sign in to export server data (${it.message})" }
                            }
                        },
                        modifier = Modifier
                            .weight(1f)
                            .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                    ) {
                        Text("Export My Data")
                    }
                    OutlinedButton(
                        onClick = {
                            scope.launch {
                                dpdpStatus = runCatching {
                                    apiService.deleteAccount()
                                    apiService.setAuthToken(null)
                                    "Account deletion workflow initiated."
                                }.getOrElse { "Sign in to request deletion (${it.message})" }
                            }
                        },
                        modifier = Modifier
                            .weight(1f)
                            .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                    ) {
                        Text("Delete Account")
                    }
                }
                dpdpStatus?.let {
                    Text(text = it, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}
