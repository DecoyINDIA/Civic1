import unittest
from tools.reference_py.classifier import HybridGrievanceClassifier


class TestClassifierAndSafety(unittest.TestCase):
    def setUp(self):
        self.clf = HybridGrievanceClassifier()

    def test_multilingual_classification(self):
        en = self.clf.classify("Large pothole near Saheed Nagar main lane", "en")
        self.assertEqual(en["category_id"], "roads_transport_infra")
        self.assertEqual(en["subcategory_id"], "potholes")
        self.assertEqual(en["default_visibility"], "public")

        hi = self.clf.classify("सड़क पर बड़ा गड्ढा है", "hi")
        self.assertEqual(hi["subcategory_id"], "potholes")

        odia = self.clf.classify("ଆମ ଗଳିରେ ଅଳିଆ ଜମା ହୋଇଛି", "or")
        self.assertEqual(odia["subcategory_id"], "garbage_accumulation")

    def test_emergency_detection_for_live_wire(self):
        res = self.clf.classify("Sparking exposed wire hanging low near electric pole in Patia")
        self.assertTrue(res["emergency"]["is_emergency"])
        self.assertIn("1912", res["emergency"]["recommended_helplines"])
        self.assertIn("not an emergency response service", res["emergency"]["disclaimer"])

    def test_pii_detection_and_redaction(self):
        raw = "Garbage pile outside my house, call 9861012345 or mail test@example.com; car OD-02-AB-1234 blocked, ID 1234 5678 9012"
        res = self.clf.classify(raw)
        self.assertIn("phone_number", res["sensitive_info_indicators"])
        self.assertIn("email_address", res["sensitive_info_indicators"])
        self.assertIn("vehicle_plate", res["sensitive_info_indicators"])
        self.assertIn("aadhaar_like_id", res["sensitive_info_indicators"])
        self.assertNotIn("9861012345", res["public_redacted_preview"])
        self.assertNotIn("OD-02-AB-1234", res["public_redacted_preview"])

    def test_low_confidence_triggers_clarification(self):
        res = self.clf.classify("Something feels wrong here")
        self.assertTrue(res["needs_clarification"])
        self.assertEqual(res["default_visibility"], "private")
