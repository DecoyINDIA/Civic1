import unittest
from datetime import date
from backend.runtime_py.operations import (
    OutboxJob,
    TransactionalOutboxWorker,
    detect_stale_authorities,
    evaluate_escalation_options,
)


class TestOperationsReliability(unittest.TestCase):
    def test_outbox_bounded_retries_and_circuit_breaker(self):
        worker = TransactionalOutboxWorker()
        job = OutboxJob("j1", "g1", "IN-OD-BBSR-BMC", "idem-op-1")

        def fail(_):
            raise RuntimeError("Upstream SMTP timeout")

        for _ in range(3):
            worker.process(job, fail)
        self.assertTrue(worker.is_circuit_open("IN-OD-BBSR-BMC"))

        job2 = OutboxJob("j2", "g2", "IN-OD-BBSR-BMC", "idem-op-2")
        res = worker.process(job2, fail)
        self.assertEqual(res.status, "deferred_circuit_open")

    def test_staleness_detector_flags_old_records(self):
        flagged = detect_stale_authorities(
            [
                {"id": "FRESH", "verification_source": "https://www.bmc.gov.in/", "last_verified_at": "2026-11-28"},
                {"id": "STALE", "verification_source": "https://example.gov.in/", "last_verified_at": "2026-01-01"},
            ],
            as_of=date(2026, 11, 28),
            max_age_days=90,
        )
        self.assertEqual(len(flagged), 1)
        self.assertEqual(flagged[0]["authority_id"], "STALE")

    def test_escalation_guidance_never_fabricates_guarantees(self):
        res = evaluate_escalation_options(
            {"id": "IN-OD-BBSR-BMC", "escalation_hierarchy": ["Zonal DC", "Municipal Commissioner", "Odisha Jana Sunani"]},
            days_since_submission=20,
        )
        self.assertTrue(res["eligible_for_escalation_guidance"])
        self.assertIn("does not fabricate statutory deadlines", res["disclosure"])
