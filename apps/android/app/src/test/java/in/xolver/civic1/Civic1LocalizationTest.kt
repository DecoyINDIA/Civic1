package `in`.xolver.civic1

import `in`.xolver.civic1.ui.localization.Civic1Language
import `in`.xolver.civic1.ui.localization.Civic1Localization
import org.junit.Assert.assertTrue
import org.junit.Test

class Civic1LocalizationTest {
    @Test
    fun allPilotLanguagesContainRequiredDisclosuresAndNavLabels() {
        for (lang in Civic1Language.entries) {
            val strings = Civic1Localization.forLanguage(lang)
            assertTrue(strings.navHome.isNotBlank())
            assertTrue(strings.navExplore.isNotBlank())
            assertTrue(strings.navReport.isNotBlank())
            assertTrue(strings.navMyReports.isNotBlank())
            assertTrue(strings.navProfile.isNotBlank())
            assertTrue(strings.independentDisclosure.contains("Civic1"))
            assertTrue(strings.emergencyDisclaimer.contains("112"))
            assertTrue(strings.noGuaranteeDisclosure.isNotBlank())
        }
    }
}
