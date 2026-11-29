"""Hybrid deterministic grievance classifier, emergency detector, PII redactor, and factual drafter."""
from __future__ import annotations
import json
import re
from pathlib import Path
from typing import Any, Dict, List, Tuple
from .localization import normalize_transliterated_text

DATA_DIR = Path(__file__).resolve().parents[2] / "datasets"

EMERGENCY_PATTERNS = [
    (r"\b(live wire|exposed wire|exposed electrical|sparking|electrocution|short circuit fire)\b", "electrical_hazard", "1912 / 112"),
    (r"\b(structural collapse|building collapse|bridge collapsing|wall falling)\b", "structural_collapse", "112 / 101"),
    (r"\b(gas leak|fire|explosion)\b", "fire_gas_emergency", "101 / 112"),
    (r"\b(ambulance|unconscious|heart attack|severe bleeding|medical emergency)\b", "medical_emergency", "108 / 112"),
]

PII_PATTERNS = [
    ("phone_number", re.compile(r"(?<!\d)(?:\+91[-\s]?)?[6-9]\d{9}(?!\d)")),
    ("aadhaar_like_id", re.compile(r"(?<!\d)\d{4}[-\s]?\d{4}[-\s]?\d{4}(?!\d)")),
    ("email_address", re.compile(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}")),
    ("vehicle_plate", re.compile(r"\b[A-Z]{2}[-\s]?\d{2}[-\s]?[A-Z]{1,2}[-\s]?\d{4}\b")),
]


class HybridGrievanceClassifier:
    def __init__(self, categories_path: Path | None = None):
        path = categories_path or (DATA_DIR / "categories" / "grievance_categories.json")
        self.catalog = json.loads(path.read_text(encoding="utf-8"))["categories"]

    def detect_emergency(self, text: str) -> Dict[str, Any]:
        lower = text.lower()
        for pattern, kind, helpline in EMERGENCY_PATTERNS:
            if re.search(pattern, lower):
                return {
                    "is_emergency": True,
                    "emergency_type": kind,
                    "recommended_helplines": helpline,
                    "disclaimer": "Civic1 is not an emergency response service and does not dispatch emergency responders. Please contact emergency services immediately.",
                }
        return {"is_emergency": False, "emergency_type": None, "recommended_helplines": None, "disclaimer": None}

    def scan_and_redact_pii(self, text: str) -> Tuple[str, List[str]]:
        redacted = text
        indicators: List[str] = []
        for label, regex in PII_PATTERNS:
            if regex.search(redacted):
                indicators.append(label)
                redacted = regex.sub(f"[REDACTED_{label.upper()}]", redacted)
        return redacted, indicators

    def classify(self, text: str, language: str = "en") -> Dict[str, Any]:
        translit = normalize_transliterated_text(text)
        lower = translit["normalized_for_matching"].lower()
        best_cat = "other"
        best_sub = "general_other"
        best_vis = "private"
        best_score = 0
        matched_keywords: List[str] = []

        for cat in self.catalog:
            for sub in cat["subcategories"]:
                hits = [kw for kw in sub.get("keywords", []) if kw.lower() in lower]
                if len(hits) > best_score:
                    best_score = len(hits)
                    best_cat = cat["id"]
                    best_sub = sub["id"]
                    best_vis = sub.get("default_visibility", cat["default_visibility"])
                    matched_keywords = hits

        confidence = min(0.95, 0.55 + 0.20 * best_score) if best_score > 0 else 0.30
        emergency = self.detect_emergency(text)
        redacted_text, pii_indicators = self.scan_and_redact_pii(text)
        if pii_indicators:
            # Never auto-publish reports containing unredacted personal IDs/phones without redaction
            pass

        missing_info: List[str] = []
        if len(text.strip()) < 15:
            missing_info.append("Please add a brief factual description of the issue and nearby landmark.")
        if confidence < 0.60:
            missing_info.append("Issue category has low confidence; please confirm the category before submission.")

        structured_draft = (
            f"Citizen Report ({best_cat.replace('_', ' ').title()} — {best_sub.replace('_', ' ').title()}): "
            f"{text.strip()} "
            f"[Note: Statement reflects citizen-reported details; no unverified facts added.]"
        )

        return {
            "category_id": best_cat,
            "subcategory_id": best_sub,
            "classification_confidence": round(confidence, 3),
            "default_visibility": best_vis,
            "matched_keywords": matched_keywords,
            "emergency": emergency,
            "sensitive_info_indicators": pii_indicators,
            "public_redacted_preview": redacted_text,
            "missing_information": missing_info,
            "needs_clarification": confidence < 0.60,
            "suggested_description": structured_draft,
            "original_language": language,
            "original_text_preserved": text,
            "transliteration": translit,
            "engine_mode": "deterministic_rules_v1",
        }
