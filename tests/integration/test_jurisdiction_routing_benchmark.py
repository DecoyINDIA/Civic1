import unittest
from tools.reference_py.jurisdiction_router import JurisdictionResolutionEngine


# Representative 20-case Bhubaneswar & Odisha pilot routing benchmark (Gate G3 >= 95% target)
BENCHMARK_CASES = [
    ("Municipal pothole in Saheed Nagar lane", 20.289, 85.847, "roads_transport_infra", "potholes", "Saheed Nagar", "IN-OD-BBSR-BMC"),
    ("Municipal pothole in Patia colony", 20.353, 85.818, "roads_transport_infra", "potholes", "Patia", "IN-OD-BBSR-BMC"),
    ("Pothole on NH-16 near Jaydev Vihar flyover", 20.2961, 85.8245, "roads_transport_infra", "potholes", "NH-16 Jaydev Vihar", "IN-NAT-NHAI"),
    ("Damaged divider on NH-16 Baramunda flyover", 20.2759, 85.7997, "roads_transport_infra", "damaged_dividers", "Baramunda NH-16", "IN-NAT-NHAI"),
    ("Damaged road on Janpath arterial corridor", 20.275, 85.8432, "roads_transport_infra", "damaged_roads", "Janpath Bhubaneswar", "IN-OD-WORKS-PWD"),
    ("Pothole on Sachivalaya Marg PWD road", 20.272, 85.833, "roads_transport_infra", "potholes", "Sachivalaya Marg", "IN-OD-WORKS-PWD"),
    ("Garbage accumulation in Nayapalli", 20.291, 85.812, "municipal_services", "garbage_accumulation", "Nayapalli", "IN-OD-BBSR-BMC"),
    ("Broken streetlight in Old Town", 20.243, 85.834, "municipal_services", "broken_streetlights", "Old Town", "IN-OD-BBSR-BMC"),
    ("Blocked stormwater drain in Laxmisagar", 20.271, 85.853, "municipal_services", "blocked_drains", "Laxmisagar", "IN-OD-BBSR-BMC"),
    ("BDA park encroachment near Chandrasekharpur", 20.325, 85.817, "municipal_services", "damaged_public_property", "BDA encroachment", "IN-OD-BBSR-BDA"),
    ("Water supply pipeline leakage in Unit-VIII", 20.281, 85.815, "water_sanitation", "water_leakage", "Unit-VIII", "IN-OD-BBSR-WATCO"),
    ("No drinking water supply in Khandagiri", 20.258, 85.785, "water_sanitation", "water_supply_interruption", "Khandagiri", "IN-OD-BBSR-WATCO"),
    ("Stormwater drainage overflow in Bapuji Nagar", 20.260, 85.841, "water_sanitation", "drainage_problems", "Bapuji Nagar", "IN-OD-BBSR-BMC"),
    ("Power outage in Sailashree Vihar", 20.338, 85.809, "electricity", "power_outages", "Sailashree Vihar", "IN-OD-CENT-TPCODL"),
    ("Exposed electrical wire near IRC Village", 20.296, 85.811, "electricity", "exposed_electrical_wires", "IRC Village", "IN-OD-CENT-TPCODL"),
    ("Transformer failure in Dumduma", 20.245, 85.784, "electricity", "transformer_failures", "Dumduma", "IN-OD-CENT-TPCODL"),
    ("Government hospital grievance at Capital Hospital", 20.259, 85.825, "healthcare", "govt_hospital_service", "Unit-VI", "IN-OD-JANASUNANI"),
    ("Delayed caste certificate at Bhubaneswar Tehsil", 20.268, 85.840, "government_administration", "delayed_certificates", "Tehsil", "IN-OD-JANASUNANI"),
    ("Dirty coach on train departing Bhubaneswar station", 20.266, 85.843, "public_transportation", "railway_grievances", "PNR 1234567890", "IN-NAT-RAILMADAD"),
    ("Deficient telecom service billing dispute", 20.290, 85.824, "consumer_utilities", "telecom_grievances", "Bhubaneswar", "IN-NAT-NCH"),
]


class TestJurisdictionRoutingBenchmark(unittest.TestCase):
    def setUp(self):
        self.router = JurisdictionResolutionEngine()

    def test_pilot_benchmark_meets_95_percent_gate_g3(self):
        passed = 0
        failures = []
        for desc, lat, lon, cat, sub, hint, expected_id in BENCHMARK_CASES:
            res = self.router.resolve(
                latitude=lat, longitude=lon, category_id=cat, subcategory_id=sub, description=desc, address_hint=hint
            )
            actual_id = res["primary_authority"]["id"]
            if actual_id == expected_id:
                passed += 1
            else:
                failures.append((desc, expected_id, actual_id))
        accuracy = passed / len(BENCHMARK_CASES)
        self.assertGreaterEqual(accuracy, 0.95, f"Routing accuracy {accuracy:.1%} < 95%; failures={failures}")

    def test_out_of_pilot_region_discloses_unsupported_coverage(self):
        res = self.router.resolve(
            latitude=28.6139, longitude=77.2090, category_id="roads_transport_infra", subcategory_id="potholes", description="Pothole in New Delhi"
        )
        self.assertFalse(res["in_pilot_coverage"])
        self.assertTrue(res["requires_clarification"])
        self.assertIn("outside the verified Bhubaneswar/Odisha pilot coverage", res["uncertainty_disclosure"])
