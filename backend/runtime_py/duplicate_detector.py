"""Duplicate detection for public infrastructure issues (CIVIC1-MASTER-001 Section 32)."""
from __future__ import annotations
import re
from typing import Any, Dict, List
from .jurisdiction_router import haversine_meters


def _tokenize(text: str) -> set[str]:
    return {t for t in re.findall(r"[a-z0-9]+", text.lower()) if len(t) > 2}


def find_potential_duplicates(
    *,
    latitude: float,
    longitude: float,
    category_id: str,
    description: str,
    visibility: str,
    existing_public_issues: List[Dict[str, Any]],
    radius_meters: float = 150.0,
) -> List[Dict[str, Any]]:
    # Section 32: Never automatically merge or expose sensitive private complaints as duplicates.
    if visibility != "public":
        return []

    query_tokens = _tokenize(description)
    matches: List[Dict[str, Any]] = []
    for issue in existing_public_issues:
        if issue.get("visibility") != "public":
            continue
        if issue.get("category_id") != category_id:
            continue
        if issue.get("internal_status") in {"resolved", "closed"}:
            continue
        dist = haversine_meters(latitude, longitude, issue["latitude"], issue["longitude"])
        if dist > radius_meters:
            continue
        other_tokens = _tokenize(issue.get("description", "") + " " + issue.get("title", ""))
        union = query_tokens | other_tokens
        jaccard = (len(query_tokens & other_tokens) / len(union)) if union else 0.0
        score = round(0.6 * (1.0 - dist / radius_meters) + 0.4 * jaccard, 3)
        if score >= 0.45:
            matches.append({
                "grievance_id": issue["id"],
                "civic1_code": issue["civic1_code"],
                "title": issue["title"],
                "distance_meters": round(dist, 1),
                "similarity_score": score,
                "suggestion": "Join and confirm this existing public issue, or continue submitting a separate report if distinct.",
            })
    matches.sort(key=lambda m: m["similarity_score"], reverse=True)
    return matches
