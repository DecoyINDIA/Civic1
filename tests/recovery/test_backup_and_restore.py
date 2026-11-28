import tempfile
import unittest
from pathlib import Path
from backend.runtime_py.storage import Civic1Store
from backend.runtime_py.operations import backup_sqlite_db, restore_sqlite_db


class TestDisasterRecoveryBackupRestore(unittest.TestCase):
    def test_backup_wipe_and_verified_restore_preserves_grievances(self):
        with tempfile.TemporaryDirectory() as tmp:
            src_db = Path(tmp) / "civic1_live.db"
            bak_db = Path(tmp) / "civic1_backup.db"
            restored_db = Path(tmp) / "civic1_restored.db"

            store = Civic1Store(str(src_db))
            user = store.create_user("DR Test Citizen", "en")
            created = store.create_grievance(
                reporter_user_id=user["id"],
                title="DR Pothole Test",
                description="Pothole near Saheed Nagar for DR verification",
                latitude=20.289,
                longitude=85.847,
            )
            store.conn.close()

            sha = backup_sqlite_db(src_db, bak_db)
            src_db.unlink()  # Simulate primary database loss
            self.assertFalse(src_db.exists())

            self.assertTrue(restore_sqlite_db(bak_db, restored_db, sha))
            restored = Civic1Store(str(restored_db))
            fetched = restored.get_grievance(created["id"], requester_user_id=user["id"])
            self.assertEqual(fetched["title"], "DR Pothole Test")
            restored.conn.close()

            # Tampered checksum must fail restore
            with self.assertRaises(ValueError):
                restore_sqlite_db(bak_db, restored_db, "0" * 64)
