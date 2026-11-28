package `in`.xolver.civic1

import `in`.xolver.civic1.ui.viewmodel.ReportViewModel

/**
 * Unit test contract verifying emergency detection and explicit citizen confirmation gate on Android.
 */
class ReportViewModelTest {
    fun testBlocksSubmissionWithoutExplicitConfirmation() {
        val vm = ReportViewModel()
        vm.updateDescription("Live wire", "Sparking exposed wire near Patia pole")
        check(vm.state.isEmergency) { "Expected emergency flag for sparking exposed wire" }
        check(!vm.canSubmit()) { "Must block submission before explicit citizen confirmation" }
        vm.setCitizenConfirmation(true)
        check(vm.canSubmit()) { "Should allow submission after explicit citizen confirmation" }
    }
}
