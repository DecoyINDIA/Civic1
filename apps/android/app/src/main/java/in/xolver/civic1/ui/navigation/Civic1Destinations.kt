package `in`.xolver.civic1.ui.navigation

/** Five-destination citizen navigation per CIVIC1-MASTER-001 Section 15. */
enum class Civic1Destination(val route: String, val labelKey: String) {
    HOME("home", "nav.home"),
    EXPLORE("explore", "nav.explore"),
    REPORT("report", "nav.report"),
    MY_REPORTS("my_reports", "nav.my_reports"),
    PROFILE("profile", "nav.profile"),
}
