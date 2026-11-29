"""Evidence upload validation, SHA-256 integrity hashing, and EXIF metadata stripping (Section 37)."""
from __future__ import annotations
import hashlib
import io
from typing import Any, Dict

ALLOWED_MIME_TYPES = {"image/jpeg", "image/png", "image/webp", "audio/mpeg", "audio/wav", "application/pdf"}
MAX_UPLOAD_BYTES = 10 * 1024 * 1024  # 10 MB


class EvidenceValidationError(ValueError):
    pass


def _verify_magic_bytes(mime_type: str, raw_bytes: bytes) -> None:
    if mime_type == "image/jpeg":
        valid = raw_bytes.startswith(b"\xff\xd8\xff")
    elif mime_type == "image/png":
        valid = raw_bytes.startswith(b"\x89PNG\r\n\x1a\n")
    elif mime_type == "image/webp":
        valid = len(raw_bytes) >= 12 and raw_bytes[:4] == b"RIFF" and raw_bytes[8:12] == b"WEBP"
    elif mime_type == "application/pdf":
        valid = raw_bytes.startswith(b"%PDF-")
        if valid:
            lowered = raw_bytes.lower()
            if any(tok in lowered for tok in (b"/javascript", b"/js ", b"/launch", b"/embeddedfile")):
                raise EvidenceValidationError("PDF contains prohibited active script or embedded executable content.")
    elif mime_type == "audio/mpeg":
        valid = raw_bytes.startswith(b"ID3") or (len(raw_bytes) >= 2 and raw_bytes[0] == 0xFF and (raw_bytes[1] & 0xE0) == 0xE0)
    elif mime_type == "audio/wav":
        valid = len(raw_bytes) >= 12 and raw_bytes[:4] == b"RIFF" and raw_bytes[8:12] == b"WAVE"
    else:
        valid = False
    if not valid:
        raise EvidenceValidationError(f"File signature does not match declared MIME type: {mime_type}")


def validate_and_sanitize_evidence(
    *,
    filename: str,
    mime_type: str,
    raw_bytes: bytes,
) -> Dict[str, Any]:
    if mime_type not in ALLOWED_MIME_TYPES:
        raise EvidenceValidationError(f"Unsupported or potentially unsafe media type: {mime_type}")
    if not raw_bytes or len(raw_bytes) > MAX_UPLOAD_BYTES:
        raise EvidenceValidationError("File is empty or exceeds 10 MB upload limit.")
    lower_name = filename.lower()
    if any(lower_name.endswith(ext) for ext in (".exe", ".sh", ".bat", ".js", ".php", ".apk")):
        raise EvidenceValidationError(f"Executable or script uploads are prohibited: {filename}")
    _verify_magic_bytes(mime_type, raw_bytes)

    sha256_orig = hashlib.sha256(raw_bytes).hexdigest()
    exif_stripped = False
    public_bytes = raw_bytes

    if mime_type in {"image/jpeg", "image/png", "image/webp"}:
        try:
            from PIL import Image
            img = Image.open(io.BytesIO(raw_bytes))
            clean = Image.new(img.mode, img.size)
            clean.putdata(list(img.getdata()))
            buf = io.BytesIO()
            fmt = "JPEG" if mime_type == "image/jpeg" else ("WEBP" if mime_type == "image/webp" else "PNG")
            if fmt == "JPEG" and clean.mode not in ("RGB", "L"):
                clean = clean.convert("RGB")
            clean.save(buf, format=fmt)
            public_bytes = buf.getvalue()
            exif_stripped = True
        except Exception as exc:
            raise EvidenceValidationError(f"Corrupted or unreadable image upload: {exc}") from exc

    return {
        "filename": filename,
        "mime_type": mime_type,
        "size_bytes": len(raw_bytes),
        "sha256_hash": sha256_orig,
        "public_sha256_hash": hashlib.sha256(public_bytes).hexdigest(),
        "exif_stripped": exif_stripped,
        "pii_redaction_status": "automated_metadata_stripped_pending_visual_review",
        "malware_scan_status": "clean_static_signature_check",
        "_sanitized_bytes": public_bytes,
    }
