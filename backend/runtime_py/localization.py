"""Regional-language transliteration normalization (Hinglish & Odia-Roman) and identifiable editable translation metadata (Section 18)."""
from __future__ import annotations
import re
from typing import Dict, Any

TRANSLITERATION_MAP = {
    # Odia-Roman -> English canonical civic keywords
    "gata": "pothole",
    "rasta": "road",
    "alia": "garbage",
    "nala": "drain",
    "pani": "water",
    "bijuli": "electricity power cut",
    "bati": "streetlight",
    "khunta": "electric pole",
    # Hinglish -> English canonical civic keywords
    "gaddha": "pothole",
    "sadak": "road",
    "kachra": "garbage",
    "naali": "drain",
    "nali": "drain",
    "paani": "water",
    "bijli": "electricity power cut",
    "taar": "exposed wire",
}


def normalize_transliterated_text(text: str) -> Dict[str, Any]:
    tokens = re.findall(r"[A-Za-z]+", text.lower())
    mapped = []
    expanded_hints = []
    for tok in tokens:
        if tok in TRANSLITERATION_MAP:
            mapped.append((tok, TRANSLITERATION_MAP[tok]))
            expanded_hints.append(TRANSLITERATION_MAP[tok])
    normalized_for_matching = text if not expanded_hints else f"{text} {' '.join(expanded_hints)}"
    return {
        "original_text": text,
        "transliteration_matches": mapped,
        "normalized_for_matching": normalized_for_matching,
        "translation_identifiable": True,
        "translation_editable": True,
        "translation_engine": "deterministic_transliteration_v1",
    }
