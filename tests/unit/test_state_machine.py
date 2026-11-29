import unittest
from tools.reference_py.state_machine import (
    GrievanceStatus,
    InvalidStateTransitionError,
    transition_status,
)


class TestGrievanceStateMachine(unittest.TestCase):
    def test_all_21_mandated_states_exist(self):
        self.assertEqual(len(GrievanceStatus), 21)

    def test_valid_lifecycle_and_official_reference_requirement(self):
        ev1 = transition_status(GrievanceStatus.DRAFT, GrievanceStatus.READY_FOR_SUBMISSION, source="classifier", actor="u1")
        self.assertEqual(ev1.new_status, "ready_for_submission")
        with self.assertRaises(InvalidStateTransitionError):
            transition_status(
                GrievanceStatus.DELIVERED_UNACKNOWLEDGED,
                GrievanceStatus.OFFICIALLY_ACKNOWLEDGED,
                source="adapter",
                actor="system",
                official_reference=None,
            )
        ev_ack = transition_status(
            GrievanceStatus.DELIVERED_UNACKNOWLEDGED,
            GrievanceStatus.OFFICIALLY_ACKNOWLEDGED,
            source="citizen_recorded",
            actor="u1",
            status_scope="official",
            official_reference="PG20261128001",
        )
        self.assertEqual(ev_ack.official_reference, "PG20261128001")

    def test_illegal_jump_rejected(self):
        with self.assertRaises(InvalidStateTransitionError):
            transition_status(GrievanceStatus.DRAFT, GrievanceStatus.RESOLVED, source="system", actor="u1")
