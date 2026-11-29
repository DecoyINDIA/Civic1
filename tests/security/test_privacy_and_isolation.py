import unittest
from tools.reference_py.storage import Civic1Store


class TestPrivacyAndIsolation(unittest.TestCase):
    def setUp(self):
        self.store = Civic1Store(":memory:")
        self.alice = self.store.create_user("Alice Citizen", "en")
        self.bob = self.store.create_user("Bob Citizen", "or")

    def test_private_grievance_never_leaks_to_public_feed_or_other_users(self):
        priv = self.store.create_grievance(
            reporter_user_id=self.alice["id"],
            title="Hospital medicine shortage",
            description="Medicine unavailable at government hospital OPD for my patient, phone 9861099999",
            latitude=20.259123,
            longitude=85.825456,
            visibility_override="public",  # Attempt to force public on sensitive healthcare category must be blocked!
        )
        self.assertEqual(priv["visibility"], "private")
        self.assertEqual(len(self.store.list_public_issues()), 0)

        with self.assertRaises(PermissionError):
            self.store.get_grievance(priv["id"], requester_user_id=self.bob["id"])

        owner_view = self.store.get_grievance(priv["id"], requester_user_id=self.alice["id"])
        self.assertEqual(owner_view["id"], priv["id"])

    def test_public_issue_redacts_pii_and_rounds_coordinates(self):
        pub = self.store.create_grievance(
            reporter_user_id=self.alice["id"],
            title="Pothole near market",
            description="Deep pothole outside shop, call 9861055555",
            latitude=20.289765,
            longitude=85.847321,
        )
        self.assertEqual(pub["visibility"], "public")
        feed = self.store.list_public_issues()
        self.assertEqual(len(feed), 1)
        self.assertNotIn("9861055555", feed[0]["description"])
        self.assertEqual(feed[0]["latitude"], 20.29)
        self.assertEqual(feed[0]["longitude"], 85.847)

    def test_dpdp_data_export_and_account_deletion(self):
        self.store.record_consent(self.alice["id"], "grievance_processing", "v1.0", True)
        g = self.store.create_grievance(
            reporter_user_id=self.alice["id"],
            title="Leaking water pipe",
            description="Pipe leaking near my house, call 9861012345",
            latitude=20.289765,
            longitude=85.847321,
        )
        exp = self.store.export_user_data(self.alice["id"])
        self.assertEqual(exp["user"]["id"], self.alice["id"])
        self.assertEqual(len(exp["consents"]), 1)

        deleted = self.store.delete_user_account(self.alice["id"])
        self.assertEqual(deleted["status"], "deleted")
        exp_after = self.store.export_user_data(self.alice["id"])
        self.assertEqual(exp_after["user"]["display_name"], "[DELETED]")
        self.assertEqual(len(exp_after["consents"]), 0)
        self.assertEqual(len(exp_after["grievances"]), 1)
        redacted_g = exp_after["grievances"][0]
        self.assertEqual(redacted_g["id"], g["id"])
        self.assertEqual(redacted_g["title"], "[REDACTED]")
        self.assertNotIn("9861012345", redacted_g["original_description"])
        self.assertEqual(redacted_g["latitude"], 20.29)
        self.assertEqual(redacted_g["longitude"], 85.85)
        self.assertFalse(self.store.is_user_active(self.alice["id"]))
