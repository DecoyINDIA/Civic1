"""Auditable 21-state Grievance State Machine (CIVIC1-MASTER-001 Section 27)."""
from __future__ import annotations
from dataclasses import dataclass, field
from datetime import datetime, timezone
from enum import Enum
from typing import Dict, List, Optional, Set


class GrievanceStatus(str, Enum):
    DRAFT = "draft"
    AWAITING_CLARIFICATION = "awaiting_clarification"
    READY_FOR_SUBMISSION = "ready_for_submission"
    AWAITING_CITIZEN_CONFIRMATION = "awaiting_citizen_confirmation"
    QUEUED = "queued"
    SUBMISSION_ATTEMPTED = "submission_attempted"
    SUBMISSION_FAILED = "submission_failed"
    DELIVERED_UNACKNOWLEDGED = "delivered_but_unacknowledged"
    OFFICIALLY_ACKNOWLEDGED = "officially_acknowledged"
    UNDER_REVIEW = "under_review"
    ASSIGNED = "assigned"
    IN_PROGRESS = "in_progress"
    ADDITIONAL_INFO_REQUESTED = "additional_information_requested"
    RESOLUTION_REPORTED = "resolution_reported"
    CITIZEN_VERIFICATION_PENDING = "citizen_verification_pending"
    RESOLVED = "resolved"
    DISPUTED = "disputed"
    REJECTED = "rejected"
    ESCALATION_REQUESTED = "escalation_requested"
    ESCALATED = "escalated"
    CLOSED = "closed"


ALLOWED_TRANSITIONS: Dict[GrievanceStatus, Set[GrievanceStatus]] = {
    GrievanceStatus.DRAFT: {
        GrievanceStatus.AWAITING_CLARIFICATION,
        GrievanceStatus.READY_FOR_SUBMISSION,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.AWAITING_CLARIFICATION: {
        GrievanceStatus.READY_FOR_SUBMISSION,
        GrievanceStatus.DRAFT,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.READY_FOR_SUBMISSION: {
        GrievanceStatus.AWAITING_CITIZEN_CONFIRMATION,
        GrievanceStatus.DRAFT,
    },
    GrievanceStatus.AWAITING_CITIZEN_CONFIRMATION: {
        GrievanceStatus.QUEUED,
        GrievanceStatus.DRAFT,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.QUEUED: {
        GrievanceStatus.SUBMISSION_ATTEMPTED,
        GrievanceStatus.SUBMISSION_FAILED,
    },
    GrievanceStatus.SUBMISSION_ATTEMPTED: {
        GrievanceStatus.DELIVERED_UNACKNOWLEDGED,
        GrievanceStatus.OFFICIALLY_ACKNOWLEDGED,
        GrievanceStatus.SUBMISSION_FAILED,
    },
    GrievanceStatus.SUBMISSION_FAILED: {
        GrievanceStatus.QUEUED,
        GrievanceStatus.AWAITING_CITIZEN_CONFIRMATION,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.DELIVERED_UNACKNOWLEDGED: {
        GrievanceStatus.OFFICIALLY_ACKNOWLEDGED,
        GrievanceStatus.ESCALATION_REQUESTED,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.OFFICIALLY_ACKNOWLEDGED: {
        GrievanceStatus.UNDER_REVIEW,
        GrievanceStatus.ASSIGNED,
        GrievanceStatus.IN_PROGRESS,
        GrievanceStatus.REJECTED,
        GrievanceStatus.ESCALATION_REQUESTED,
    },
    GrievanceStatus.UNDER_REVIEW: {
        GrievanceStatus.ASSIGNED,
        GrievanceStatus.IN_PROGRESS,
        GrievanceStatus.ADDITIONAL_INFO_REQUESTED,
        GrievanceStatus.REJECTED,
        GrievanceStatus.ESCALATION_REQUESTED,
    },
    GrievanceStatus.ASSIGNED: {
        GrievanceStatus.IN_PROGRESS,
        GrievanceStatus.ADDITIONAL_INFO_REQUESTED,
        GrievanceStatus.RESOLUTION_REPORTED,
        GrievanceStatus.ESCALATION_REQUESTED,
    },
    GrievanceStatus.IN_PROGRESS: {
        GrievanceStatus.ADDITIONAL_INFO_REQUESTED,
        GrievanceStatus.RESOLUTION_REPORTED,
        GrievanceStatus.ESCALATION_REQUESTED,
        GrievanceStatus.REJECTED,
    },
    GrievanceStatus.ADDITIONAL_INFO_REQUESTED: {
        GrievanceStatus.IN_PROGRESS,
        GrievanceStatus.UNDER_REVIEW,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.RESOLUTION_REPORTED: {
        GrievanceStatus.CITIZEN_VERIFICATION_PENDING,
        GrievanceStatus.RESOLVED,
        GrievanceStatus.DISPUTED,
    },
    GrievanceStatus.CITIZEN_VERIFICATION_PENDING: {
        GrievanceStatus.RESOLVED,
        GrievanceStatus.DISPUTED,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.DISPUTED: {
        GrievanceStatus.ESCALATION_REQUESTED,
        GrievanceStatus.IN_PROGRESS,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.ESCALATION_REQUESTED: {
        GrievanceStatus.ESCALATED,
        GrievanceStatus.SUBMISSION_FAILED,
    },
    GrievanceStatus.ESCALATED: {
        GrievanceStatus.UNDER_REVIEW,
        GrievanceStatus.IN_PROGRESS,
        GrievanceStatus.RESOLUTION_REPORTED,
        GrievanceStatus.CLOSED,
    },
    GrievanceStatus.RESOLVED: {GrievanceStatus.CLOSED, GrievanceStatus.DISPUTED},
    GrievanceStatus.REJECTED: {GrievanceStatus.ESCALATION_REQUESTED, GrievanceStatus.CLOSED},
    GrievanceStatus.CLOSED: set(),
}


@dataclass(frozen=True)
class StatusEvent:
    previous_status: Optional[str]
    new_status: str
    status_scope: str  # "internal" or "official"
    source: str
    actor: str
    timestamp: str
    supporting_info: Dict[str, str] = field(default_factory=dict)
    official_reference: Optional[str] = None


class InvalidStateTransitionError(ValueError):
    pass


def transition_status(
    current: GrievanceStatus,
    target: GrievanceStatus,
    *,
    source: str,
    actor: str,
    status_scope: str = "internal",
    supporting_info: Optional[Dict[str, str]] = None,
    official_reference: Optional[str] = None,
) -> StatusEvent:
    if target not in ALLOWED_TRANSITIONS.get(current, set()):
        raise InvalidStateTransitionError(
            f"Illegal grievance status transition: {current.value} -> {target.value}"
        )
    if target == GrievanceStatus.OFFICIALLY_ACKNOWLEDGED and not official_reference:
        raise InvalidStateTransitionError(
            "Cannot transition to officially_acknowledged without a verified official_reference."
        )
    return StatusEvent(
        previous_status=current.value,
        new_status=target.value,
        status_scope=status_scope,
        source=source,
        actor=actor,
        timestamp=datetime.now(timezone.utc).isoformat(),
        supporting_info=supporting_info or {},
        official_reference=official_reference,
    )
