use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::ImageFormat;
use std::io::Cursor;

pub const DEFAULT_MAX_EVIDENCE_BYTES: usize = 10 * 1024 * 1024;

pub fn max_evidence_bytes() -> usize {
    std::env::var("EVIDENCE_MAX_BYTES")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_MAX_EVIDENCE_BYTES)
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, &'static str> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() {
        return Err("Invalid base64 length");
    }
    STANDARD
        .decode(&clean)
        .map_err(|_| "Invalid base64 encoding")
}

pub fn valid_magic_bytes(mime_type: &str, bytes: &[u8]) -> bool {
    match mime_type {
        "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/png" => bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
        "image/webp" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "application/pdf" => bytes.starts_with(b"%PDF-"),
        "audio/wav" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "audio/mpeg" => {
            bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
        }
        _ => false,
    }
}

/// Re-encodes supported raster images (JPEG, PNG, WebP) to strip all EXIF, GPS,
/// XMP, IPTC, and trailing metadata chunks. Returns `(sanitized_bytes, exif_stripped)`.
pub fn strip_image_metadata(
    mime_type: &str,
    bytes: &[u8],
) -> Result<(Vec<u8>, bool), &'static str> {
    let format = match mime_type {
        "image/jpeg" => ImageFormat::Jpeg,
        "image/png" => ImageFormat::Png,
        "image/webp" => ImageFormat::WebP,
        "application/pdf" | "audio/wav" | "audio/mpeg" => {
            return Ok((bytes.to_vec(), false));
        }
        _ => return Err("Unsupported evidence MIME type."),
    };

    let decoded = image::load_from_memory_with_format(bytes, format)
        .map_err(|_| "Invalid or corrupted image payload.")?;
    let mut out = Cursor::new(Vec::new());
    decoded
        .write_to(&mut out, format)
        .map_err(|_| "Failed to re-encode image without metadata.")?;
    Ok((out.into_inner(), true))
}
