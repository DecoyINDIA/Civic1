package `in`.xolver.civic1.ui.localization

/**
 * In-app localization bundles for English, Hindi, and Odia,
 * synchronized with packages/localization/{en,hi,or}.json.
 */
enum class Civic1Language(val code: String, val nativeLabel: String) {
    EN("en", "English"),
    HI("hi", "हिन्दी"),
    OR("or", "ଓଡ଼ିଆ"),
}

data class Civic1Strings(
    val navHome: String,
    val navExplore: String,
    val navReport: String,
    val navMyReports: String,
    val navProfile: String,
    val reportIssueCta: String,
    val confirmSubmitCta: String,
    val saveDraftCta: String,
    val verifyResolutionCta: String,
    val confirmIssueCta: String,
    val independentDisclosure: String,
    val emergencyDisclaimer: String,
    val noGuaranteeDisclosure: String,
    val pilotCoverageBadge: String,
    val trustCitizenReported: String,
    val trustCommunityConfirmed: String,
    val trustModerated: String,
    val trustOfficiallyAcknowledged: String,
    val trustAuthorityResolution: String,
    val trustCitizenVerified: String,
    val explicitConfirmCheckbox: String,
)

object Civic1Localization {
    fun forLanguage(lang: Civic1Language): Civic1Strings = when (lang) {
        Civic1Language.EN -> Civic1Strings(
            navHome = "Home",
            navExplore = "Explore",
            navReport = "Report",
            navMyReports = "My Reports",
            navProfile = "Profile",
            reportIssueCta = "Report an Issue",
            confirmSubmitCta = "Confirm & Submit",
            saveDraftCta = "Save Offline Draft",
            verifyResolutionCta = "Verify Resolution",
            confirmIssueCta = "Confirm Issue",
            independentDisclosure = "Civic1 is an independent citizen platform by Xolver and is not affiliated with any government agency.",
            emergencyDisclaimer = "Civic1 is not an emergency service. Call 112 (Emergency), 108 (Ambulance), or 1912 (Electricity Hazard) immediately.",
            noGuaranteeDisclosure = "Submitting prepares or transmits your report through available channels; Civic1 cannot guarantee government action.",
            pilotCoverageBadge = "Pilot Coverage: Bhubaneswar, Odisha",
            trustCitizenReported = "Citizen Reported",
            trustCommunityConfirmed = "Community Confirmed",
            trustModerated = "Moderated",
            trustOfficiallyAcknowledged = "Officially Acknowledged",
            trustAuthorityResolution = "Authority Reported Resolution",
            trustCitizenVerified = "Citizen Verified Resolution",
            explicitConfirmCheckbox = "I confirm this report is accurate and want Civic1 to prepare/submit it.",
        )

        Civic1Language.HI -> Civic1Strings(
            navHome = "होम",
            navExplore = "खोजें",
            navReport = "रिपोर्ट करें",
            navMyReports = "मेरी रिपोर्ट",
            navProfile = "प्रोफ़ाइल",
            reportIssueCta = "समस्या रिपोर्ट करें",
            confirmSubmitCta = "पुष्टि करें और भेजें",
            saveDraftCta = "ऑफ़लाइन ड्राफ्ट सहेजें",
            verifyResolutionCta = "समाधान सत्यापित करें",
            confirmIssueCta = "समस्या की पुष्टि करें",
            independentDisclosure = "Civic1 एक स्वतंत्र नागरिक मंच है और किसी भी सरकारी संस्था से संबद्ध नहीं है।",
            emergencyDisclaimer = "Civic1 आपातकालीन सेवा नहीं है। तत्काल खतरे के लिए 112, 108, या 1912 पर कॉल करें।",
            noGuaranteeDisclosure = "शिकायत दर्ज करना उपलब्ध माध्यमों से आपकी रिपोर्ट भेजने में सहायता करता है; Civic1 सरकारी कार्रवाई की गारंटी नहीं दे सकता।",
            pilotCoverageBadge = "पायलट क्षेत्र: भुवनेश्वर, ओडिशा",
            trustCitizenReported = "नागरिक द्वारा रिपोर्ट",
            trustCommunityConfirmed = "समुदाय द्वारा पुष्ट",
            trustModerated = "मॉडरेटेड",
            trustOfficiallyAcknowledged = "आधिकारिक रूप से प्राप्त",
            trustAuthorityResolution = "प्राधिकरण द्वारा समाधान सूचित",
            trustCitizenVerified = "नागरिक द्वारा सत्यापित समाधान",
            explicitConfirmCheckbox = "मैं पुष्टि करता/करती हूँ कि यह रिपोर्ट सही है और इसे भेजने के लिए सहमत हूँ।",
        )

        Civic1Language.OR -> Civic1Strings(
            navHome = "ହୋମ୍",
            navExplore = "ଖୋଜନ୍ତୁ",
            navReport = "ଅଭିଯୋଗ କରନ୍ତୁ",
            navMyReports = "ମୋ ଅଭିଯୋଗ",
            navProfile = "ପ୍ରୋଫାଇଲ୍",
            reportIssueCta = "ସମସ୍ୟା ଅଭିଯୋଗ କରନ୍ତୁ",
            confirmSubmitCta = "ନିଶ୍ଚିତ କରନ୍ତୁ ଏବଂ ପଠାନ୍ତୁ",
            saveDraftCta = "ଅଫଲାଇନ୍ ଡ୍ରାଫ୍ଟ ସେଭ୍ କରନ୍ତୁ",
            verifyResolutionCta = "ସମାଧାନ ଯାଞ୍ଚ କରନ୍ତୁ",
            confirmIssueCta = "ସମସ୍ୟା ନିଶ୍ଚିତ କରନ୍ତୁ",
            independentDisclosure = "Civic1 ଏକ ସ୍ୱାଧୀନ ନାଗରିକ ମଞ୍ଚ ଏବଂ କୌଣସି ସରକାରୀ ସଂସ୍ଥା ସହିତ ଜଡିତ ନୁହେଁ।",
            emergencyDisclaimer = "Civic1 ଜରୁରୀକାଳୀନ ସେବା ନୁହେଁ। ତୁରନ୍ତ ବିପଦ ପାଇଁ 112, 108, କିମ୍ବା 1912 ରେ କଲ୍ କରନ୍ତୁ।",
            noGuaranteeDisclosure = "ଅଭିଯୋଗ ଦାଖଲ କରିବା ଉପଲବ୍ଧ ମାଧ୍ୟମରେ ସାହାଯ୍ୟ କରେ; Civic1 ସରକାରୀ କାର୍ଯ୍ୟାନୁଷ୍ଠାନର ଗ୍ୟାରେଣ୍ଟି ଦିଏ ନାହିଁ।",
            pilotCoverageBadge = "ପାଇଲଟ୍ ଅଞ୍ଚଳ: ଭୁବନେଶ୍ୱର, ଓଡ଼ିଶା",
            trustCitizenReported = "ନାଗରିକ ଅଭିଯୋଗ",
            trustCommunityConfirmed = "ସମ୍ପ୍ରଦାୟ ନିଶ୍ଚିତ",
            trustModerated = "ମଡେରେଟେଡ୍",
            trustOfficiallyAcknowledged = "ଆଧିକାରିକ ଭାବେ ଗ୍ରହୀତ",
            trustAuthorityResolution = "କର୍ତ୍ତୃପକ୍ଷ ଦ୍ୱାରା ସମାଧାନ ସୂଚିତ",
            trustCitizenVerified = "ନାଗରିକ ଦ୍ୱାରା ଯାଞ୍ଚ ସମାଧାନ",
            explicitConfirmCheckbox = "ମୁଁ ନିଶ୍ଚିତ କରୁଛି ଯେ ଏହି ଅଭିଯୋଗ ସଠିକ୍ ଏବଂ ଏହାକୁ ପଠାଇବାକୁ ଅନୁମତି ଦେଉଛି।",
        )
    }
}
