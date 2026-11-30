use std::collections::HashMap;

use lofty::ogg::{OggPictureStorage, VorbisComments};
use lofty::picture::Picture;

use crate::errors::{AppResult, TagDeckError};
use crate::metadata::artwork::build_lofty_picture;
use crate::metadata::key_notation::format_key;
use crate::models::settings::KeyNotation;
use crate::models::tags::{
    ArtworkUpdateOp, PatchValue, RawTagEntry, RawTagMutation, UnifiedMetadata,
};

use super::{
    apply_bool_string, clean_opt, parse_year_from_date, resolve_rating_scale_100,
};

const FIELD_MAP: &[(&str, &str)] = &[
    ("title", "TITLE"),
    ("artist", "ARTIST"),
    ("album", "ALBUM"),
    ("albumArtist", "ALBUMARTIST"),
    ("genre", "GENRE"),
    ("trackNumber", "TRACKNUMBER"),
    ("totalTracks", "TRACKTOTAL"),
    ("discNumber", "DISCNUMBER"),
    ("totalDiscs", "DISCTOTAL"),
    ("subtitle", "SUBTITLE"),
    ("comments", "COMMENT"),
    ("composer", "COMPOSER"),
    ("compilation", "COMPILATION"),
    ("mixName", "MIXNAME"),
    ("trackVersion", "VERSION"),
    ("remixer", "REMIXER"),
    ("recordLabel", "LABEL"),
    ("catalogNumber", "CATALOGNUMBER"),
    ("mood", "MOOD"),
    ("grouping", "GROUPING"),
    ("customDjTags", "DJTAGS"),
    ("trackNotes", "TRACK_NOTES"),
    ("producer", "PRODUCER"),
    ("lyricist", "LYRICIST"),
    ("engineer", "ENGINEER"),
    ("publisher", "PUBLISHER"),
    ("copyright", "COPYRIGHT"),
    ("isrc", "ISRC"),
    ("barcode", "BARCODE"),
    ("originalArtist", "ORIGINALARTIST"),
    ("originalAlbum", "ORIGINALALBUM"),
    ("originalReleaseDate", "ORIGINALDATE"),
    ("website", "WEBSITE"),
    ("language", "LANGUAGE"),
    ("musicbrainzTrackId", "MUSICBRAINZ_TRACKID"),
    ("musicbrainzAlbumId", "MUSICBRAINZ_ALBUMID"),
    ("musicbrainzArtistId", "MUSICBRAINZ_ARTISTID"),
    ("lyrics", "LYRICS"),
    ("syncedLyrics", "SYNCEDLYRICS"),
];

pub fn is_protected_vorbis_key(key: &str) -> (bool, Option<String>) {
    let up = key.to_ascii_uppercase();
    if up.starts_with("REPLAYGAIN_") || up.starts_with("R128_") {
        (true, Some(format!("ReplayGain / R128 loudness ({})", key)))
    } else if up.starts_with("SERATO") || up.starts_with("TRAKTOR") {
        (true, Some(format!("DJ analysis data ({})", key)))
    } else {
        (false, None)
    }
}

pub fn read_vorbis(
    tag: &VorbisComments,
    container_label: &str,
) -> (UnifiedMetadata, Vec<RawTagEntry>, Vec<String>) {
    let mut meta = UnifiedMetadata::default();
    let mut raw = Vec::new();
    let mut protected_summary = Vec::new();

    meta.title = clean_opt(tag.get("TITLE"));
    meta.artist = clean_opt(tag.get("ARTIST"));
    meta.album = clean_opt(tag.get("ALBUM"));
    meta.album_artist = clean_opt(tag.get("ALBUMARTIST"));
    meta.genre = clean_opt(tag.get("GENRE"));

    let date_val = clean_opt(tag.get("DATE")).or_else(|| clean_opt(tag.get("YEAR")));
    if let Some(ref d) = date_val {
        meta.year = parse_year_from_date(d);
        meta.release_date = Some(d.clone());
    }

    meta.track_number = tag.get("TRACKNUMBER").and_then(|s| s.trim().parse().ok());
    meta.total_tracks = tag
        .get("TRACKTOTAL")
        .or_else(|| tag.get("TOTALTRACKS"))
        .and_then(|s| s.trim().parse().ok());
    meta.disc_number = tag.get("DISCNUMBER").and_then(|s| s.trim().parse().ok());
    meta.total_discs = tag
        .get("DISCTOTAL")
        .or_else(|| tag.get("TOTALDISCS"))
        .and_then(|s| s.trim().parse().ok());
    meta.subtitle = clean_opt(tag.get("SUBTITLE"));
    meta.comments = clean_opt(tag.get("COMMENT")).or_else(|| clean_opt(tag.get("DESCRIPTION")));
    meta.composer = clean_opt(tag.get("COMPOSER"));
    meta.compilation = apply_bool_string(tag.get("COMPILATION"));

    meta.bpm = tag
        .get("BPM")
        .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|b| *b > 0.0);
    meta.musical_key = clean_opt(tag.get("INITIALKEY")).or_else(|| clean_opt(tag.get("KEY")));
    meta.mix_name = clean_opt(tag.get("MIXNAME"));
    meta.track_version = clean_opt(tag.get("VERSION"));
    meta.remixer = clean_opt(tag.get("REMIXER"));
    meta.record_label = clean_opt(tag.get("LABEL"));
    meta.catalog_number = clean_opt(tag.get("CATALOGNUMBER"));
    meta.energy_level = tag
        .get("ENERGYLEVEL")
        .and_then(|s| s.trim().parse::<u8>().ok());
    meta.mood = clean_opt(tag.get("MOOD"));
    meta.rating = tag.get("RATING").and_then(resolve_rating_scale_100);
    meta.grouping = clean_opt(tag.get("GROUPING"));
    meta.custom_dj_tags = clean_opt(tag.get("DJTAGS"));
    meta.track_notes = clean_opt(tag.get("TRACK_NOTES"));

    meta.producer = clean_opt(tag.get("PRODUCER"));
    meta.lyricist = clean_opt(tag.get("LYRICIST"));
    meta.engineer = clean_opt(tag.get("ENGINEER"));
    meta.publisher = clean_opt(tag.get("PUBLISHER")).or_else(|| meta.record_label.clone());
    meta.copyright = clean_opt(tag.get("COPYRIGHT"));
    meta.isrc = clean_opt(tag.get("ISRC"));
    meta.barcode = clean_opt(tag.get("BARCODE"));
    meta.original_artist = clean_opt(tag.get("ORIGINALARTIST"));
    meta.original_album = clean_opt(tag.get("ORIGINALALBUM"));
    meta.original_release_date = clean_opt(tag.get("ORIGINALDATE"));
    meta.website = clean_opt(tag.get("WEBSITE"));
    meta.language = clean_opt(tag.get("LANGUAGE"));
    meta.musicbrainz_track_id = clean_opt(tag.get("MUSICBRAINZ_TRACKID"));
    meta.musicbrainz_album_id = clean_opt(tag.get("MUSICBRAINZ_ALBUMID"));
    meta.musicbrainz_artist_id = clean_opt(tag.get("MUSICBRAINZ_ARTISTID"));

    meta.lyrics = clean_opt(tag.get("LYRICS")).or_else(|| clean_opt(tag.get("UNSYNCEDLYRICS")));
    meta.synced_lyrics = clean_opt(tag.get("SYNCEDLYRICS"));

    for (idx, (k, v)) in tag.items().enumerate() {
        let (is_protected, protection_reason) = is_protected_vorbis_key(k);
        if let Some(ref reason) = protection_reason {
            if !protected_summary.contains(reason) {
                protected_summary.push(reason.clone());
            }
        }
        raw.push(RawTagEntry {
            uid: format!("vc:{}:{}", idx, k),
            key: k.to_string(),
            display_name: k.to_string(),
            container: container_label.to_string(),
            value_preview: v.chars().take(180).collect(),
            is_binary: false,
            is_protected,
            protection_reason,
            byte_size: v.len(),
            editable: !is_protected,
        });
    }

    (meta, raw, protected_summary)
}

pub fn apply_vorbis_patch(
    tag: &mut VorbisComments,
    fields: &HashMap<String, PatchValue>,
    raw_mutations: &[RawTagMutation],
    key_storage_notation: KeyNotation,
) -> AppResult<()> {
    for &(field_name, vc_key) in FIELD_MAP {
        if let Some(patch) = fields.get(field_name) {
            match patch {
                PatchValue::Keep => {}
                PatchValue::Clear => {
                    let _ = tag.remove(vc_key).count();
                }
                PatchValue::Set { .. } => {
                    let val = if field_name == "compilation" {
                        patch.as_bool().map(|b| if b { "1" } else { "0" }.to_string())
                    } else if let Some(s) = patch.as_str() {
                        Some(s.trim().to_string())
                    } else {
                        patch.as_u32().map(|n| n.to_string())
                    };
                    if let Some(v) = val {
                        if v.is_empty() {
                            let _ = tag.remove(vc_key).count();
                        } else {
                            tag.insert(vc_key.to_string(), v);
                        }
                    }
                }
            }
        }
    }

    if let Some(patch) = fields.get("bpm") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = tag.remove("BPM").count();
            }
            PatchValue::Set { .. } => {
                if let Some(bpm) = patch.as_f64() {
                    let formatted = if bpm.fract().abs() < 1e-6 {
                        format!("{}", bpm.round() as u32)
                    } else {
                        format!("{:.2}", bpm).trim_end_matches('0').trim_end_matches('.').to_string()
                    };
                    tag.insert("BPM".to_string(), formatted);
                }
            }
        }
    }

    if let Some(patch) = fields.get("musicalKey") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = tag.remove("INITIALKEY").count();
            }
            PatchValue::Set { .. } => {
                if let Some(raw_key) = patch.as_str() {
                    let trimmed = raw_key.trim();
                    if trimmed.is_empty() {
                        let _ = tag.remove("INITIALKEY").count();
                    } else {
                        tag.insert(
                            "INITIALKEY".to_string(),
                            format_key(trimmed, key_storage_notation),
                        );
                    }
                }
            }
        }
    }

    if let Some(patch) = fields.get("energyLevel") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = tag.remove("ENERGYLEVEL").count();
            }
            PatchValue::Set { .. } => {
                if let Some(e) = patch.as_u32() {
                    tag.insert("ENERGYLEVEL".to_string(), e.to_string());
                }
            }
        }
    }

    if let Some(patch) = fields.get("rating") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = tag.remove("RATING").count();
            }
            PatchValue::Set { .. } => {
                if let Some(stars) = patch.as_u8() {
                    if stars == 0 {
                        let _ = tag.remove("RATING").count();
                    } else {
                        tag.insert("RATING".to_string(), (stars.clamp(1, 5) * 20).to_string());
                    }
                }
            }
        }
    }

    let year_patch = fields.get("year");
    let date_patch = fields.get("releaseDate");
    if year_patch.is_some() || date_patch.is_some() {
        let resolved = match date_patch {
            Some(PatchValue::Set { .. }) => {
                date_patch.and_then(|p| p.as_str()).map(|s| s.trim().to_string())
            }
            Some(PatchValue::Clear) => Some(String::new()),
            _ => None,
        }
        .or_else(|| match year_patch {
            Some(PatchValue::Set { .. }) => {
                year_patch.and_then(|p| p.as_u32()).map(|y| y.to_string())
            }
            Some(PatchValue::Clear) => Some(String::new()),
            _ => None,
        });

        if let Some(val) = resolved {
            if val.is_empty() {
                let _ = tag.remove("DATE").count();
                let _ = tag.remove("YEAR").count();
            } else {
                tag.insert("DATE".to_string(), val);
            }
        }
    }

    // Raw mutations
    for m in raw_mutations {
        let key = m.key.trim();
        let (is_prot, _) = is_protected_vorbis_key(key);
        if is_prot && !m.allow_protected {
            return Err(TagDeckError::ProtectedFrame(key.to_string()));
        }
        match m.op.as_str() {
            "add" | "update" => {
                let val = m.value.clone().unwrap_or_default();
                tag.insert(key.to_ascii_uppercase(), val);
            }
            "delete" => {
                let _ = tag.remove(key).count();
            }
            _ => {}
        }
    }

    Ok(())
}

pub fn apply_ogg_picture_storage<S: OggPictureStorage>(
    storage: &mut S,
    op: &ArtworkUpdateOp,
) -> AppResult<()> {
    match op.op.as_str() {
        "" | "keep" => {}
        "clearAll" => {
            while !storage.pictures().is_empty() {
                let _ = storage.remove_picture(0);
            }
        }
        "setFront" => {
            if let Some(ref b64) = op.data_base64 {
                let mime = op.mime_type.as_deref().unwrap_or("image/jpeg");
                let pic_type = op
                    .picture_type
                    .map(Into::into)
                    .unwrap_or(lofty::picture::PictureType::CoverFront);
                let pic = build_lofty_picture(pic_type, mime, op.description.clone(), b64)?;
                storage.remove_picture_type(pic_type);
                storage
                    .insert_picture(pic, None)
                    .map_err(|e| TagDeckError::ImageError(e.to_string()))?;
            }
        }
        "replaceAll" => {
            while !storage.pictures().is_empty() {
                let _ = storage.remove_picture(0);
            }
            if let Some(ref items) = op.items {
                for item in items {
                    let pic = build_lofty_picture(
                        item.picture_type.into(),
                        &item.mime_type,
                        item.description.clone(),
                        &item.data_base64,
                    )?;
                    storage
                        .insert_picture(pic, None)
                        .map_err(|e| TagDeckError::ImageError(e.to_string()))?;
                }
            }
        }
        "removeAt" => {
            if let Some(idx) = op.index {
                if idx < storage.pictures().len() {
                    let _ = storage.remove_picture(idx);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn pictures_from_storage<S: OggPictureStorage>(storage: &S) -> Vec<&Picture> {
    storage.pictures().iter().map(|(p, _)| p).collect()
}
