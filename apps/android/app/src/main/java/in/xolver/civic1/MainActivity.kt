package `in`.xolver.civic1

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddCircle
import androidx.compose.material.icons.filled.Explore
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Person
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import dagger.hilt.android.AndroidEntryPoint
import `in`.xolver.civic1.data.remote.Civic1ApiService
import `in`.xolver.civic1.data.repository.GrievanceRepository
import `in`.xolver.civic1.ui.localization.Civic1Language
import `in`.xolver.civic1.ui.localization.Civic1Localization
import `in`.xolver.civic1.ui.navigation.Civic1Destination
import `in`.xolver.civic1.ui.screens.ExploreScreen
import `in`.xolver.civic1.ui.screens.HomeScreen
import `in`.xolver.civic1.ui.screens.MyReportsScreen
import `in`.xolver.civic1.ui.screens.ProfileScreen
import `in`.xolver.civic1.ui.screens.ReportScreen
import `in`.xolver.civic1.ui.theme.Civic1Theme
import `in`.xolver.civic1.ui.viewmodel.ReportViewModel
import `in`.xolver.civic1.work.GrievanceSyncWorker
import javax.inject.Inject

/**
 * Entry point for Civic1 Native Android (Jetpack Compose + Material 3).
 * Independent citizen platform by Xolver — not affiliated with any government body.
 */
@AndroidEntryPoint
class MainActivity : ComponentActivity() {

    @Inject
    lateinit var repository: GrievanceRepository

    @Inject
    lateinit var apiService: Civic1ApiService

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            Civic1Theme {
                Civic1App(
                    repository = repository,
                    api = apiService,
                )
            }
        }
    }
}

@Composable
fun Civic1App(
    repository: GrievanceRepository,
    api: Civic1ApiService,
    reportViewModel: ReportViewModel = hiltViewModel(),
) {
    val context = LocalContext.current

    var currentLanguage by remember { mutableStateOf(Civic1Language.EN) }
    val strings = remember(currentLanguage) { Civic1Localization.forLanguage(currentLanguage) }

    val reports by repository.observeAllReports().collectAsState(initial = emptyList())
    val pendingSyncCount = reports.count { it.syncState == "QUEUED_UPLOAD" || it.syncState == "SYNC_FAILED" }

    val navController = rememberNavController()
    val backStackEntry by navController.currentBackStackEntryAsState()
    val currentRoute = backStackEntry?.destination?.route ?: Civic1Destination.HOME.route

    Scaffold(
        bottomBar = {
            NavigationBar {
                Civic1Destination.entries.forEach { dest ->
                    val label = when (dest) {
                        Civic1Destination.HOME -> strings.navHome
                        Civic1Destination.EXPLORE -> strings.navExplore
                        Civic1Destination.REPORT -> strings.navReport
                        Civic1Destination.MY_REPORTS -> strings.navMyReports
                        Civic1Destination.PROFILE -> strings.navProfile
                    }
                    val icon = when (dest) {
                        Civic1Destination.HOME -> Icons.Default.Home
                        Civic1Destination.EXPLORE -> Icons.Default.Explore
                        Civic1Destination.REPORT -> Icons.Default.AddCircle
                        Civic1Destination.MY_REPORTS -> Icons.Default.Folder
                        Civic1Destination.PROFILE -> Icons.Default.Person
                    }
                    NavigationBarItem(
                        selected = currentRoute == dest.route,
                        onClick = {
                            navController.navigate(dest.route) {
                                popUpTo(Civic1Destination.HOME.route) { saveState = true }
                                launchSingleTop = true
                                restoreState = true
                            }
                        },
                        icon = { Icon(imageVector = icon, contentDescription = label) },
                        label = { Text(label) },
                    )
                }
            }
        },
    ) { innerPadding ->
        NavHost(
            navController = navController,
            startDestination = Civic1Destination.HOME.route,
            modifier = Modifier.padding(innerPadding),
        ) {
            composable(Civic1Destination.HOME.route) {
                HomeScreen(
                    strings = strings,
                    localReportsCount = reports.size,
                    pendingSyncCount = pendingSyncCount,
                    onStartReport = { catId, titlePrefix ->
                        if (catId != null && titlePrefix != null) {
                            reportViewModel.applyCategoryPreset(catId, titlePrefix)
                        }
                        navController.navigate(Civic1Destination.REPORT.route) {
                            launchSingleTop = true
                        }
                    },
                    onOpenMyReports = {
                        navController.navigate(Civic1Destination.MY_REPORTS.route) { launchSingleTop = true }
                    },
                    onOpenExplore = {
                        navController.navigate(Civic1Destination.EXPLORE.route) { launchSingleTop = true }
                    },
                )
            }
            composable(Civic1Destination.EXPLORE.route) {
                ExploreScreen(
                    strings = strings,
                    repository = repository,
                )
            }
            composable(Civic1Destination.REPORT.route) {
                ReportScreen(
                    strings = strings,
                    viewModel = reportViewModel,
                    languageCode = currentLanguage.code,
                    onCallHelpline = { number ->
                        val intent = Intent(Intent.ACTION_DIAL, Uri.parse("tel:$number"))
                        context.startActivity(intent)
                    },
                    onDraftQueuedForSync = {
                        GrievanceSyncWorker.enqueueOneTimeSync(context)
                        navController.navigate(Civic1Destination.MY_REPORTS.route) {
                            launchSingleTop = true
                        }
                    },
                )
            }
            composable(Civic1Destination.MY_REPORTS.route) {
                MyReportsScreen(
                    strings = strings,
                    reports = reports,
                    repository = repository,
                    onTriggerSync = { GrievanceSyncWorker.enqueueOneTimeSync(context) },
                )
            }
            composable(Civic1Destination.PROFILE.route) {
                ProfileScreen(
                    strings = strings,
                    currentLanguage = currentLanguage,
                    onSelectLanguage = { currentLanguage = it },
                    apiService = api,
                )
            }
        }
    }
}
