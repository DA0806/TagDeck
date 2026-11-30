use std::collections::HashMap;

use lofty::iff::aiff::AiffTextChunks;
use lofty::iff::wav::RiffInfoList;

use crate::metadata::adapters::{clean_opt, merge_missing_text, parse_pair, parse_year_from_date};
use crate::models::tags::{PatchValue, RawTagEntry, UnifiedMetadata};

pub fn read_riff_info_fallback(
    riff: &RiffInfoList,
    meta: &mut UnifiedMetadata,
    raw: &mut Vec<RawTagEntry>,
) {
    merge_missing_text(&mut meta.title, clean_opt(riff.get("INAM")));
    merge_missing_text(&mut meta.artist, clean_opt(riff.get("IART")));
    merge_missing_text(&mut meta.album, clean_opt(riff.get("IPRD")));
    merge_missing_text(&mut meta.genre, clean_opt(riff.get("IGNR")));
    merge_missing_text(&mut meta.comments, clean_opt(riff.get("ICMT")));
    merge_missing_text(&mut meta.copyright, clean_opt(riff.get("ICOP")));

    if meta.year.is_none() {
        if let Some(icrd) = riff.get("ICRD") {
            meta.year = parse_year_from_date(icrd);
            if meta.release_date.is_none() {
                meta.release_date = clean_opt(Some(icrd));
            }
        }
    }

    if meta.track_number.is_none() {
        if let Some(itrk) = riff.get("ITRK") {
            let (n, t) = parse_pair(itrk);
            meta.track_number = n;
            if meta.total_tracks.is_none() {
                meta.total_tracks = t;
            }
        }
    }

    for (idx, (k, v)) in riff.into_iter().enumerate() {
        raw.push(RawTagEntry {
            uid: format!("riff:{}:{}", idx, k),
            key: k.to_string(),
            display_name: format!("RIFF {}", k),
            container: "RIFF INFO".to_string(),
            value_preview: v.to_string(),
            is_binary: false,
            is_protected: false,
            protection_reason: None,
            byte_size: v.len(),
            editable: false,
        });
    }
}

pub fn sync_riff_info_from_patch(
    riff: &mut RiffInfoList,
    fields: &HashMap<String, PatchValue>,
) {
    let mapping = [
        ("title", "INAM"),
        ("artist", "IART"),
        ("album", "IPRD"),
        ("genre", "IGNR"),
        ("comments", "ICMT"),
        ("copyright", "ICOP"),
    ];

    for (field_name, riff_key) in mapping {
        if let Some(patch) = fields.get(field_name) {
            match patch {
                PatchValue::Keep => {}
                PatchValue::Clear => {
                    let _ = riff.remove(riff_key);
                }
                PatchValue::Set { .. } => {
                    if let Some(s) = patch.as_str() {
                        if s.trim().is_empty() {
                            let _ = riff.remove(riff_key);
                        } else {
                            riff.insert(riff_key.to_string(), s.trim().to_string());
                        }
                    }
                }
            }
        }
    }

    if let Some(patch) = fields.get("year") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = riff.remove("ICRD");
            }
            PatchValue::Set { .. } => {
                if let Some(y) = patch.as_u32() {
                    riff.insert("ICRD".to_string(), y.to_string());
                }
            }
        }
    }

    if let Some(patch) = fields.get("trackNumber") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = riff.remove("ITRK");
            }
            PatchValue::Set { .. } => {
                if let Some(n) = patch.as_u32() {
                    riff.insert("ITRK".to_string(), n.to_string());
                }
            }
        }
    }
}

pub fn read_aiff_text_fallback(
    chunks: &AiffTextChunks,
    meta: &mut UnifiedMetadata,
    raw: &mut Vec<RawTagEntry>,
) {
    merge_missing_text(&mut meta.title, clean_opt(chunks.name.as_deref()));
    merge_missing_text(&mut meta.artist, clean_opt(chunks.author.as_deref()));
    merge_missing_text(&mut meta.copyright, clean_opt(chunks.copyright.as_deref()));
    if meta.comments.is_none() {
        if let Some(ref comments) = chunks.comments {
            if let Some(first) = comments.first() {
                meta.comments = clean_opt(Some(&first.text));
            }
        } else if let Some(ref annotations) = chunks.annotations {
            if let Some(first) = annotations.first() {
                meta.comments = clean_opt(Some(first));
            }
        }
    }

    if let Some(ref name) = chunks.name {
        raw.push(RawTagEntry {
            uid: "aiff:NAME".to_string(),
            key: "NAME".to_string(),
            display_name: "AIFF NAME".to_string(),
            container: "AIFF Chunks".to_string(),
            value_preview: name.clone(),
            is_binary: false,
            is_protected: false,
            protection_reason: None,
            byte_size: name.len(),
            editable: false,
        });
    }
    if let Some(ref author) = chunks.author {
        raw.push(RawTagEntry {
            uid: "aiff:AUTH".to_string(),
            key: "AUTH".to_string(),
            display_name: "AIFF AUTH".to_string(),
            container: "AIFF Chunks".to_string(),
            value_preview: author.clone(),
            is_binary: false,
            is_protected: false,
            protection_reason: None,
            byte_size: author.len(),
            editable: false,
        });
    }
    if let Some(ref copyright) = chunks.copyright {
        raw.push(RawTagEntry {
            uid: "aiff:COPY".to_string(),
            key: "(c) ".to_string(),
            display_name: "AIFF (c)".to_string(),
            container: "AIFF Chunks".to_string(),
            value_preview: copyright.clone(),
            is_binary: false,
            is_protected: false,
            protection_reason: None,
            byte_size: copyright.len(),
            editable: false,
        });
    }
}
