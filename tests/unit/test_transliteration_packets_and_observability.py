import unittest
from backend.runtime_py.classifier import HybridGrievanceClassifier
from backend.runtime_py.storage import Civic1Store
from backend.runtime_py.packet_exporter import build_official_submission_packet, build_escalation_packet
from backend.runtime_py.observability import ObservabilityRegistry


class TestSprint4Capabilities(unittest.TestCase):
    def test_odia_roman_and_hinglish_transliteration_classification(self):
        clf = HybridGrievanceClassifier()
        odia_roman = clf.classify("Saheed Nagar rasta re bada gata achhi", "or")
        self.assertEqual(odia_roman["subcategory_id"], "potholes")
        self.assertEqual(odia_roman["original_text_preserved"], "Saheed Nagar rasta re bada gata achhi")
        self.assertTrue(odia_roman["transliteration"]["translation_editable"])

        hinglish = clf.classify("Hamare gali mein bahut kachra jama hai", "hi")
        self.assertEqual(hinglish["subcategory_id"], "garbage_accumulation")

    def test_official_submission_and_escalation_packets(self):
        store = Civic1Store(":memory:")
        user = store.create_user("Prakash", "or")
        created = store.create_grievance(
            reporter_user_id=user["id"],
            title="Water pipe burst in Unit-VIII",
            description="Water pipeline leakage near Unit-VIII road",
            latitude=20.281,
            longitude=85.815,
        )
        g = store.get_grievance(created["id"], user["id"])
        auth = store.router.authorities[g["assigned_authority_id"]]
        pkt = build_official_submission_packet(g, auth)
        self.assertEqual(pkt["authority_id"], "IN-OD-BBSR-WATCO")
        self.assertIn("not affiliated with any government authority", pkt["copy_paste_text"])

        esc = build_escalation_packet(g, auth, "No repair after 15 days", timeline=[{"status": "delivered_but_unacknowledged"}])
        self.assertGreaterEqual(len(esc["escalation_hierarchy"]), 2)
        self.assertIn("never fabricates statutory deadlines", esc["disclosure"])

    def test_observability_prometheus_and_ai_cost_cap_fallback(self):
        obs = ObservabilityRegistry(ai_daily_budget_usd=1.00)
        self.assertTrue(obs.can_use_external_ai(0.60))
        self.assertFalse(obs.can_use_external_ai(0.50))  # Exceeds daily $1.00 cap -> deterministic fallback
        self.assertEqual(obs.counters["ai_budget_fallbacks_total"], 1)
        prom = obs.render_prometheus()
        self.assertIn("civic1_ai_budget_fallbacks_total 1", prom)
