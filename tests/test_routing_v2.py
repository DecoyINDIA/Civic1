import json
import unittest
from pathlib import Path

from tools.reference_py.classifier import HybridGrievanceClassifier
from tools.reference_py.jurisdiction_router import JurisdictionResolutionEngine

ROOT_DIR = Path(__file__).resolve().parents[1]
FIXTURE_PATH = ROOT_DIR / "tests" / "conformance" / "routing_benchmark_v2.json"
AUTHORITIES_PATH = ROOT_DIR / "datasets" / "authorities" / "bhubaneswar_odisha_authorities.json"
CATEGORIES_PATH = ROOT_DIR / "datasets" / "categories" / "grievance_categories.json"


class TestRoutingBenchmarkV2(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.fixture = json.loads(FIXTURE_PATH.read_text(encoding="utf-8"))
        cls.authorities_doc = json.loads(AUTHORITIES_PATH.read_text(encoding="utf-8"))
        cls.categories_doc = json.loads(CATEGORIES_PATH.read_text(encoding="utf-8"))
        cls.router = JurisdictionResolutionEngine()
        cls.classifier = HybridGrievanceClassifier()

    def test_benchmark_has_at_least_100_cases_and_valid_refs(self) -> None:
        cases = self.fixture["cases"]
        self.assertGreaterEqual(len(cases), 100)

        valid_auths = {a["id"] for a in self.authorities_doc["authorities"]}
        valid_cats = {
            c["id"]: {s["id"] for s in c["subcategories"]}
            for c in self.categories_doc["categories"]
        }

        for case in cases + self.fixture["out_of_pilot_cases"]:
            self.assertIn(case["expected_authority_id"], valid_auths, case["id"])
            self.assertIn(case["category_id"], valid_cats, case["id"])
            self.assertIn(
                case["subcategory_id"],
                valid_cats[case["category_id"]],
                case["id"],
            )

    def test_authority_contacts_audit_metadata(self) -> None:
        for auth in self.authorities_doc["authorities"]:
            status = auth.get("verification_status")
            self.assertIn(status, {"VERIFIED", "UNVERIFIED_NEEDS_LIVE_CHECK"}, auth["id"])
            if status == "VERIFIED":
                self.assertTrue(auth.get("source_url"), auth["id"])
                self.assertEqual(auth.get("verified_at"), "2026-11-29", auth["id"])

    def test_routing_v2_accuracy_python_oracle(self) -> None:
        cases = self.fixture["cases"]
        passed = 0
        failures = []
        for case in cases:
            res = self.router.resolve(
                latitude=case["latitude"],
                longitude=case["longitude"],
                category_id=case["category_id"],
                subcategory_id=case["subcategory_id"],
                description=case["description"],
                address_hint=case["address_hint"],
            )
            actual_id = res["primary_authority"]["id"]
            if (
                actual_id == case["expected_authority_id"]
                and res["in_pilot_coverage"] == case["expected_in_pilot_coverage"]
            ):
                passed += 1
            else:
                failures.append(
                    (
                        case["id"],
                        (case["expected_authority_id"], case["expected_in_pilot_coverage"]),
                        (actual_id, res["in_pilot_coverage"]),
                    )
                )

        accuracy = passed / len(cases)
        self.assertGreaterEqual(
            accuracy,
            self.fixture["min_accuracy"],
            f"Routing v2 accuracy {accuracy:.1%} < {self.fixture['min_accuracy']:.1%}; failures={failures}",
        )

    def test_out_of_pilot_boundary_cases(self) -> None:
        for case in self.fixture["out_of_pilot_cases"]:
            res = self.router.resolve(
                latitude=case["latitude"],
                longitude=case["longitude"],
                category_id=case["category_id"],
                subcategory_id=case["subcategory_id"],
                description=case["description"],
                address_hint=case["address_hint"],
            )
            self.assertEqual(res["primary_authority"]["id"], case["expected_authority_id"], case["id"])
            self.assertEqual(res["in_pilot_coverage"], case["expected_in_pilot_coverage"], case["id"])
            self.assertEqual(res["requires_clarification"], case["expected_requires_clarification"], case["id"])
            self.assertIn(case["expected_disclosure_substring"], res["uncertainty_disclosure"], case["id"])

    def test_emergency_detection_cases(self) -> None:
        for case in self.fixture["emergency_cases"]:
            em = self.classifier.detect_emergency(case["text"])
            self.assertEqual(em["is_emergency"], case["expected_is_emergency"], case["id"])
            self.assertEqual(em["emergency_type"], case["expected_emergency_type"], case["id"])
            self.assertIn(case["expected_helpline_substring"], em["recommended_helplines"] or "", case["id"])
            self.assertIn("not an emergency response service", em["disclaimer"] or "", case["id"])
