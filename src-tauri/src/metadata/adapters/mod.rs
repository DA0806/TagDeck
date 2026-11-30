pub mod aac_adts_adapter;
pub mod id3v2_adapter;
pub mod mp4_adapter;
pub mod riff_aiff_adapter;
pub mod vorbis_adapter;

use sha2::{Digest, Sha256};

use crate::models::tags::{RawTagEntry, UnifiedMetadata};

pub fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub fn parse_pair(raw: &str) -> (Option<u32>, Option<u32>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    if let Some((a, b)) = trimmed.split_once('/') {
        (
            a.trim().parse::<u32>().ok(),
            b.trim().parse::<u32>().ok(),
        )
    } else {
        (trimmed.parse::<u32>().ok(), None)
    }
}

pub fn format_pair(num: Option<u32>, total: Option<u32>) -> Option<String> {
    match (num, total) {
        (Some(n), Some(t)) if t > 0 => Some(format!("{}/{}", n, t)),
        (Some(n), _) => Some(n.to_string()),
        (None, Some(t)) if t > 0 => Some(format!("0/{}", t)),
        _ => None,
    }
}

pub fn parse_year_from_date(raw: &str) -> Option<u32> {
    let digits: String = raw.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 4 {
        digits[..4].parse::<u32>().ok()
    } else {
        None
    }
}

pub fn parse_lrc_to_pairs(lrc: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for line in lrc.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('[') {
            if let Some((ts_str, text)) = rest.split_once(']') {
                if let Some(ms) = parse_lrc_timestamp(ts_str) {
                    out.push((ms, text.trim().to_string()));
                    continue;
                }
            }
        }
        out.push((0, trimmed.to_string()));
    }
    out
}

fn parse_lrc_timestamp(ts: &str) -> Option<u32> {
    let (min_s, sec_s) = ts.trim().split_once(':')?;
    let mins: u32 = min_s.parse().ok()?;
    let secs: f64 = sec_s.parse().ok()?;
    Some(((mins as f64 * 60.0 + secs) * 1000.0).round() as u32)
}

pub fn format_pairs_to_lrc(pairs: &[(u32, String)]) -> String {
    pairs
        .iter()
        .map(|(ms, text)| {
            let total_secs = *ms as f64 / 1000.0;
            let mins = (total_secs / 60.0).floor() as u32;
            let secs = total_secs - (mins as f64 * 60.0);
            format!("[{:02}:{:05.2}] {}", mins, secs, text)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn format_hex_preview(bytes: &[u8]) -> String {
    let max = bytes.len().min(24);
    let hex = hex::encode(&bytes[..max]);
    if bytes.len() > max {
        format!("<binary {} bytes: {}...>", bytes.len(), hex)
    } else {
        format!("<binary {} bytes: {}>", bytes.len(), hex)
    }
}

pub fn compute_protected_fingerprint(raw_tags: &[RawTagEntry]) -> Vec<(String, usize, String)> {
    let mut items: Vec<(String, usize, String)> = raw_tags
        .iter()
        .filter(|r| r.is_protected)
        .map(|r| {
            let mut hasher = Sha256::new();
            hasher.update(r.uid.as_bytes());
            hasher.update(r.value_preview.as_bytes());
            (r.uid.clone(), r.byte_size, hex::encode(hasher.finalize()))
        })
        .collect();
    items.sort_by(|a, b| a.0.cmp(&b.0));
    items
}

pub fn apply_bool_string(val: Option<&str>) -> Option<bool> {
    val.and_then(|s| match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    })
}

pub fn merge_missing_text(target: &mut Option<String>, candidate: Option<String>) {
    if target.is_none() {
        *target = candidate;
    }
}

pub fn resolve_rating_scale_100(raw: &str) -> Option<u8> {
    let v = raw.trim().parse::<f64>().ok()?;
    if v <= 0.0 {
        return None;
    }
    if v <= 5.0 {
        Some((v.round() as u8).clamp(1, 5))
    } else {
        Some(((v / 20.0).round() as u8).clamp(1, 5))
    }
}

pub fn set_or_clear_pair(
    existing_num: Option<u32>,
    existing_tot: Option<u32>,
    num_patch: Option<&crate::models::tags::PatchValue>,
    tot_patch: Option<&crate::models::tags::PatchValue>,
) -> Option<Option<String>> {
    if num_patch.is_none() && tot_patch.is_none() {
        return None;
    }
    let next_num = match num_patch {
        Some(crate::models::tags::PatchValue::Keep) | None => existing_num,
        Some(crate::models::tags::PatchValue::Clear) => None,
        Some(p) => p.as_u32(),
    };
    let next_tot = match tot_patch {
        Some(crate::models::tags::PatchValue::Keep) | None => existing_tot,
        Some(crate::models::tags::PatchValue::Clear) => None,
        Some(p) => p.as_u32(),
    };
    Some(format_pair(next_num, next_tot))
}

pub fn _ensure_metadata_unused(_: &UnifiedMetadata) {}
