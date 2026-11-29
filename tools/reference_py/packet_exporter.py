"""Generates structured Level C/D assisted submission packets and escalation documents without inventing facts."""
from __future__ import annotations
from datetime import datetime, timezone
from typing import Any, Dict, List


def build_official_submission_packet(grievance: Dict[str, Any], authority: Dict[str, Any]) -> Dict[str, Any]:
    portal = authority.get("official_grievance_portal") or authority.get("official_website")
    contacts = authority.get("verified_contacts", {})
    text_body = (
        f"GRIEVANCE SUBMISSION PACKET (Prepared via Civic1 — Independent Citizen Platform)\n"
        f"Civic1 Reference: {grievance['civic1_code']}\n"
        f"Target Authority: {authority['official_name']} ({authority['id']})\n"
        f"Submission Capability Level: Level {authority['submission_capability_level']}\n"
        f"Official Portal: {portal}\n"
        f"Title: {grievance['title']}\n"
        f"Citizen-Reported Description: {grievance['original_description']}\n"
        f"Coordinates: {grievance['latitude']}, {grievance['longitude']}\n"
        f"Disclosure: This packet contains citizen-reported facts only. Civic1 is an independent platform and is not affiliated with any government authority.\n"
    )
    return {
        "packet_type": "official_submission_packet",
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "civic1_code": grievance["civic1_code"],
        "authority_id": authority["id"],
        "authority_name": authority["official_name"],
        "capability_level": authority["submission_capability_level"],
        "official_portal_url": portal,
        "verified_contacts": contacts,
        "required_documents": authority.get("required_documents", []),
        "copy_paste_text": text_body,
    }


def build_escalation_packet(
    grievance: Dict[str, Any],
    authority: Dict[str, Any],
    reason: str,
    timeline: List[Dict[str, Any]],
) -> Dict[str, Any]:
    hierarchy = authority.get("escalation_hierarchy", [])
    return {
        "packet_type": "official_escalation_packet",
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "civic1_code": grievance["civic1_code"],
        "original_official_reference": grievance.get("official_reference"),
        "authority_id": authority["id"],
        "escalation_hierarchy": hierarchy,
        "escalation_reason": reason,
        "status_event_count": len(timeline),
        "disclosure": "Civic1 prepares escalation packets using verified authority hierarchies and never fabricates statutory deadlines or guarantees government action.",
    }
