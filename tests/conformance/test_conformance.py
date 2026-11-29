import json
import unittest
from pathlib import Path

from tools.reference_py.classifier import HybridGrievanceClassifier
from tools.reference_py.jurisdiction_router import JurisdictionResolutionEngine
from tools.reference_py.state_machine import (
    GrievanceStatus,
    InvalidStateTransitionError,
    transition_status,
)
from tools.reference_py.storage import approx_public_coord

CONFORMANCE_DIR = Path(__file__).resolve().parent


def _load_fixture(name: str) -> dict:
    return json.loads((CONFORMANCE_DIR / name).read_text(encoding="utf-8"))


class TestGoldenConformanceFixtures(unittest.TestCase):
    def test_routing_benchmark_conformance(self):
        fixture = _load_fixture("routing_benchmark.json")
        router = JurisdictionResolutionEngine()
        cases = fixture["cases"]
        passed = 0
        failures = []
        for case in cases:
            res = router.resolve(
                latitude=case["latitude"],
                longitude=case["longitude"],
                category_id=case["category_id"],
                subcategory_id=case["subcategory_id"],
                description=case["description"],
                address_hint=case["address_hint"],
            )
            actual_id = res["primary_authority"]["id"]
            if actual_id == case["expected_authority_id"] and res["in_pilot_coverage"] == case["expected_in_pilot_coverage"]:
                passed += 1
            else:
                failures.append((case["id"], case["expected_authority_id"], actual_id))
        accuracy = passed / len(cases)
        self.assertGreaterEqual(accuracy, fixture["min_accuracy"], f"Routing accuracy {accuracy:.1%}; failures={failures}")

        for case in fixture["out_of_pilot_cases"]:
            res = router.resolve(
                latitude=case["latitude"],
                longitude=case["longitude"],
                category_id=case["category_id"],
                subcategory_id=case["subcategory_id"],
                description=case["description"],
                address_hint=case["address_hint"],
            )
            self.assertEqual(res["primary_authority"]["id"], case["expected_authority_id"])
            self.assertEqual(res["in_pilot_coverage"], case["expected_in_pilot_coverage"])
            self.assertEqual(res["requires_clarification"], case["expected_requires_clarification"])
            self.assertIn(case["expected_disclosure_substring"], res["uncertainty_disclosure"])

    def test_state_machine_conformance(self):
        fixture = _load_fixture("state_machine_transitions.json")
        self.assertEqual(len(GrievanceStatus), len(fixture["expected_states"]))
        self.assertEqual({s.value for s in GrievanceStatus}, set(fixture["expected_states"]))

        for case in fixture["transitions"]:
            from_status = GrievanceStatus(case["from"])
            to_status = GrievanceStatus(case["to"])
            if case["allowed"]:
                ev = transition_status(
                    from_status,
                    to_status,
                    source="conformance",
                    actor="test",
                    official_reference=case["official_reference"],
                )
                self.assertEqual(ev.new_status, case["to"], case["id"])
            else:
                with self.assertRaises(InvalidStateTransitionError, msg=case["id"]):
                    transition_status(
                        from_status,
                        to_status,
                        source="conformance",
                        actor="test",
                        official_reference=case["official_reference"],
                    )

    def test_pii_redaction_conformance(self):
        fixture = _load_fixture("pii_redaction.json")
        clf = HybridGrievanceClassifier()
        for case in fixture["cases"]:
            redacted, indicators = clf.scan_and_redact_pii(case["input"])
            for expected_ind in case["expected_indicators"]:
                self.assertIn(expected_ind, indicators, case["id"])
            if not case["expected_indicators"]:
                self.assertEqual(indicators, [], case["id"])
            for forbidden in case["forbidden_substrings"]:
                self.assertNotIn(forbidden, redacted, case["id"])
            for token in case["expected_tokens"]:
                self.assertIn(token, redacted, case["id"])

    def test_coordinate_rounding_conformance(self):
        fixture = _load_fixture("coordinate_rounding.json")
        for case in fixture["cases"]:
            self.assertAlmostEqual(approx_public_coord(case["input"]), case["expected"], places=6, msg=case["id"])

    def test_classifier_conformance(self):
        fixture = _load_fixture("classifier.json")
        clf = HybridGrievanceClassifier()
        for case in fixture["cases"]:
            res = clf.classify(case["text"], case["language"])
            self.assertEqual(res["category_id"], case["expected_category_id"], case["id"])
            self.assertEqual(res["subcategory_id"], case["expected_subcategory_id"], case["id"])
            self.assertEqual(res["default_visibility"], case["expected_default_visibility"], case["id"])
            self.assertEqual(res["emergency"]["is_emergency"], case["expected_is_emergency"], case["id"])
            self.assertEqual(res["needs_clarification"], case["expected_needs_clarification"], case["id"])
            if case.get("expected_emergency_type"):
                self.assertEqual(res["emergency"]["emergency_type"], case["expected_emergency_type"], case["id"])
            if case.get("expected_helpline_substring"):
                self.assertIn(case["expected_helpline_substring"], res["emergency"]["recommended_helplines"], case["id"])
