"""Independent Government Submission Adapters (CIVIC1-MASTER-001 Sections 25 & 26)."""
from __future__ import annotations
from dataclasses import dataclass
from typing import Any, Dict, List, Optional


@dataclass(frozen=True)
class AdapterResult:
    capability_level: str
    adapter_name: str
    submission_status: str  # queued | delivered_unacknowledged | assisted_ready | manual_packet_ready | unsupported
    official_reference: Optional[str]
    disclosure: str
    next_steps: List[str]
    idempotency_key: str


class GovernmentSubmissionAdapter:
    def capabilities(self, authority: Dict[str, Any]) -> Dict[str, Any]:
        level = authority["submission_capability_level"]
        return {
            "authority_id": authority["id"],
            "capability_level": level,
            "supports_direct_api": False,  # No Level A APIs currently authorized
            "supports_official_email": level == "B" and bool(authority.get("verified_contacts", {}).get("email")),
            "supports_assisted_portal": level in {"B", "C"} and bool(authority.get("official_grievance_portal")),
            "supports_status_sync": False,
            "supports_escalation_api": False,
            "unsupported_operations_note": "Direct government submission API (Level A) is not authorized for this authority. Civic1 never fabricates official acknowledgements.",
        }

    def prepare_and_submit(
        self,
        *,
        grievance: Dict[str, Any],
        authority: Dict[str, Any],
        idempotency_key: str,
        citizen_confirmed: bool,
        seen_idempotency_keys: set[str],
    ) -> AdapterResult:
        if not citizen_confirmed:
            raise PermissionError("Explicit citizen confirmation is required before external submission.")
        if idempotency_key in seen_idempotency_keys:
            raise ValueError(f"Duplicate submission prevented for idempotency_key={idempotency_key}")

        level = authority["submission_capability_level"]
        seen_idempotency_keys.add(idempotency_key)

        if level == "B" and authority.get("verified_contacts", {}).get("email"):
            email = authority["verified_contacts"]["email"]
            return AdapterResult(
                capability_level="B",
                adapter_name="official_email_outbox_adapter",
                submission_status="delivered_unacknowledged",
                official_reference=None,  # Email delivery NEVER proves official registration
                disclosure=(
                    f"Prepared structured grievance for verified official email channel ({email}). "
                    "Email delivery does not constitute official registration until the authority issues a reference number."
                ),
                next_steps=[
                    f"Verify delivery to {email} via SMTP outbox worker.",
                    "Record the official grievance ID when received from the authority.",
                ],
                idempotency_key=idempotency_key,
            )

        if level in {"B", "C"} and authority.get("official_grievance_portal"):
            portal = authority["official_grievance_portal"]
            return AdapterResult(
                capability_level="C",
                adapter_name="assisted_portal_adapter",
                submission_status="assisted_ready",
                official_reference=None,
                disclosure=(
                    f"Direct API integration is not available for {authority['official_name']}. "
                    "Civic1 has prepared your structured grievance packet for assisted submission on the official portal without bypassing authentication or CAPTCHA."
                ),
                next_steps=[
                    f"Open official portal: {portal}",
                    "Paste the structured grievance text and attach your evidence.",
                    "Enter the official reference number back into Civic1 to track progress.",
                ],
                idempotency_key=idempotency_key,
            )

        if level == "D":
            return AdapterResult(
                capability_level="D",
                adapter_name="manual_procedure_adapter",
                submission_status="manual_packet_ready",
                official_reference=None,
                disclosure="Digital integration is unavailable; generated a printable/manual grievance packet with verified contact details.",
                next_steps=["Submit via verified helpline or office diary and log receipt number in Civic1."],
                idempotency_key=idempotency_key,
            )

        return AdapterResult(
            capability_level="E",
            adapter_name="unsupported_channel_adapter",
            submission_status="unsupported",
            official_reference=None,
            disclosure="No verified submission channel exists for this authority yet; grievance preserved locally and flagged for authority registry research.",
            next_steps=["Monitor Civic1 authority registry updates."],
            idempotency_key=idempotency_key,
        )
