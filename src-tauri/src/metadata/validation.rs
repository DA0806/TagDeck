use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::errors::{AppResult, TagDeckError};
use crate::models::tags::{PatchValue, SaveTrackRequest};

pub fn modified_ms(path: &Path) -> AppResult<i64> {
    let meta = std::fs::metadata(path)?;
    let modified = meta.modified().unwrap_or(UNIX_EPOCH);
    let duration = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(duration.as_millis() as i64)
}

pub fn validate_pre_write(req: &SaveTrackRequest) -> AppResult<()> {
    let path = Path::new(&req.path);
    if !path.exists() {
        return Err(TagDeckError::FileNotFound(req.path.clone()));
    }

    let meta = std::fs::metadata(path)?;
    if meta.permissions().readonly() {
        return Err(TagDeckError::FileReadOnly(req.path.clone()));
    }

    // Verify we can open for read+write right now (detects external process locks on Windows)
    if let Err(err) = std::fs::OpenOptions::new().read(true).write(true).open(path) {
        return match err.kind() {
            std::io::ErrorKind::PermissionDenied => {
                Err(TagDeckError::FileReadOnly(req.path.clone()))
            }
            _ => Err(TagDeckError::FileLocked(format!("{}: {}", req.path, err))),
        };
    }

    if req.expected_modified_ms > 0 {
        let current_ms = modified_ms(path)?;
        // Allow small filesystem timestamp quantization tolerance (<= 1500ms)
        if (current_ms - req.expected_modified_ms).abs() > 1500 {
            return Err(TagDeckError::ExternalModification(req.path.clone()));
        }
    }

    validate_patch_fields(req)
}

pub fn validate_patch_fields(req: &SaveTrackRequest) -> AppResult<()> {
    if let Some(PatchValue::Set { .. }) = req.fields.get("bpm") {
        let bpm = req.fields.get("bpm").and_then(|p| p.as_f64()).ok_or_else(|| {
            TagDeckError::Validation("BPM must be a valid positive number".to_string())
        })?;
        if !(1.0..=999.99).contains(&bpm) {
            return Err(TagDeckError::Validation(format!(
                "BPM {} out of valid range (1.0 - 999.99)",
                bpm
            )));
        }
    }

    if let Some(PatchValue::Set { .. }) = req.fields.get("year") {
        let yr = req.fields.get("year").and_then(|p| p.as_u32()).ok_or_else(|| {
            TagDeckError::Validation("Year must be a valid 4-digit integer".to_string())
        })?;
        if !(1000..=9999).contains(&yr) {
            return Err(TagDeckError::Validation(format!(
                "Year {} out of valid range (1000 - 9999)",
                yr
            )));
        }
    }

    if let Some(PatchValue::Set { .. }) = req.fields.get("energyLevel") {
        let energy = req
            .fields
            .get("energyLevel")
            .and_then(|p| p.as_u32())
            .ok_or_else(|| {
                TagDeckError::Validation("Energy level must be an integer between 1 and 10".to_string())
            })?;
        if !(1..=10).contains(&energy) {
            return Err(TagDeckError::Validation(format!(
                "Energy level {} out of valid range (1 - 10)",
                energy
            )));
        }
    }

    if let Some(PatchValue::Set { .. }) = req.fields.get("rating") {
        let rating = req
            .fields
            .get("rating")
            .and_then(|p| p.as_u32())
            .ok_or_else(|| {
                TagDeckError::Validation("Rating must be an integer between 0 and 5".to_string())
            })?;
        if rating > 5 {
            return Err(TagDeckError::Validation(format!(
                "Rating {} out of valid range (0 - 5)",
                rating
            )));
        }
    }

    if let Some(isrc_patch) = req.fields.get("isrc") {
        if let Some(isrc) = isrc_patch.as_str() {
            let norm = isrc.trim().replace('-', "").to_ascii_uppercase();
            if !norm.is_empty() {
                let valid = norm.len() == 12
                    && norm[..2].chars().all(|c| c.is_ascii_alphabetic())
                    && norm[2..5].chars().all(|c| c.is_ascii_alphanumeric())
                    && norm[5..12].chars().all(|c| c.is_ascii_digit());
                if !valid {
                    return Err(TagDeckError::Validation(format!(
                        "ISRC '{}' must match 12-character CCXXXYYNNNNN format",
                        isrc
                    )));
                }
            }
        }
    }

    Ok(())
}
