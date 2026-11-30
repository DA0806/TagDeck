use std::borrow::Cow;
use std::collections::HashMap;

use lofty::mp4::{Atom, AtomData, AtomIdent, Ilst};
use lofty::picture::Picture;

use crate::errors::{AppResult, TagDeckError};
use crate::metadata::artwork::build_lofty_picture;
use crate::metadata::key_notation::format_key;
use crate::models::settings::KeyNotation;
use crate::models::tags::{
    ArtworkUpdateOp, PatchValue, RawTagEntry, RawTagMutation, UnifiedMetadata,
};

use super::{clean_opt, format_hex_preview, parse_year_from_date, resolve_rating_scale_100};

const FREEFORM_MAP: &[(&str, &str)] = &[
    ("subtitle", "SUBTITLE"),
    ("mixName", "MIXNAME"),
    ("trackVersion", "VERSION"),
    ("remixer", "REMIXER"),
    ("recordLabel", "LABEL"),
    ("catalogNumber", "CATALOGNUMBER"),
    ("mood", "MOOD"),
    ("customDjTags", "DJTAGS"),
    ("trackNotes", "TRACK_NOTES"),
    ("producer", "PRODUCER"),
    ("lyricist", "LYRICIST"),
    ("engineer", "ENGINEER"),
    ("publisher", "PUBLISHER"),
    ("isrc", "ISRC"),
    ("barcode", "BARCODE"),
    ("originalArtist", "ORIGINALARTIST"),
    ("originalAlbum", "ORIGINALALBUM"),
    ("originalReleaseDate", "ORIGINALDATE"),
    ("website", "WEBSITE"),
    ("language", "LANGUAGE"),
    ("musicbrainzTrackId", "MusicBrainz Track Id"),
    ("musicbrainzAlbumId", "MusicBrainz Album Id"),
    ("musicbrainzArtistId", "MusicBrainz Artist Id"),
    ("syncedLyrics", "SYNCEDLYRICS"),
];

fn fourcc(code: &str) -> AtomIdent<'static> {
    let b = code.as_bytes();
    AtomIdent::Fourcc([b[0], b[1], b[2], b[3]])
}

fn freeform_ident(name: &'static str) -> AtomIdent<'static> {
    AtomIdent::Freeform {
        mean: Cow::Borrowed("com.apple.iTunes"),
        name: Cow::Borrowed(name),
    }
}

fn freeform_owned(mean: String, name: String) -> AtomIdent<'static> {
    AtomIdent::Freeform {
        mean: Cow::Owned(mean),
        name: Cow::Owned(name),
    }
}

fn format_atom_ident(ident: &AtomIdent<'_>) -> String {
    match ident {
        AtomIdent::Fourcc(bytes) => String::from_utf8_lossy(bytes).to_string(),
        AtomIdent::Freeform { mean, name } => format!("----:{}:{}", mean, name),
    }
}

fn get_text_atom(ilst: &Ilst, ident: &AtomIdent<'_>) -> Option<String> {
    let atom = ilst.get(ident)?;
    for data in atom.data() {
        match data {
            AtomData::UTF8(s) | AtomData::UTF16(s) => return clean_opt(Some(s)),
            _ => {}
        }
    }
    None
}

fn get_freeform_ci(ilst: &Ilst, name: &str) -> Option<String> {
    for atom in ilst {
        if let AtomIdent::Freeform { mean, name: atom_name } = atom.ident() {
            if mean.eq_ignore_ascii_case("com.apple.iTunes") && atom_name.eq_ignore_ascii_case(name) {
                for data in atom.data() {
                    if let AtomData::UTF8(s) | AtomData::UTF16(s) = data {
                        return clean_opt(Some(s));
                    }
                }
            }
        }
    }
    None
}

fn set_utf8_atom(ilst: &mut Ilst, ident: AtomIdent<'static>, val: String) {
    ilst.replace_atom(Atom::new(ident, AtomData::UTF8(val)));
}

fn parse_pair_atom(ilst: &Ilst, ident: &AtomIdent<'_>) -> (Option<u32>, Option<u32>) {
    let Some(atom) = ilst.get(ident) else {
        return (None, None);
    };
    for data in atom.data() {
        if let AtomData::Unknown { data: bytes, .. } = data {
            if bytes.len() >= 6 {
                let n = u16::from_be_bytes([bytes[2], bytes[3]]) as u32;
                let t = u16::from_be_bytes([bytes[4], bytes[5]]) as u32;
                return (
                    if n > 0 { Some(n) } else { None },
                    if t > 0 { Some(t) } else { None },
                );
            }
        }
    }
    (None, None)
}

fn set_pair_atom(ilst: &mut Ilst, ident: AtomIdent<'static>, n: Option<u32>, t: Option<u32>) {
    if n.is_none() && t.is_none() {
        let _ = ilst.remove(&ident);
        return;
    }
    let num = n.unwrap_or(0).min(u16::MAX as u32) as u16;
    let tot = t.unwrap_or(0).min(u16::MAX as u32) as u16;
    let mut bytes = vec![0u8; 8];
    bytes[2..4].copy_from_slice(&num.to_be_bytes());
    bytes[4..6].copy_from_slice(&tot.to_be_bytes());
    ilst.replace_atom(Atom::new(
        ident,
        AtomData::Unknown {
            code: lofty::mp4::DataType::Reserved,
            data: bytes,
        },
    ));
}

pub fn is_protected_mp4_ident(ident_str: &str) -> (bool, Option<String>) {
    let low = ident_str.to_ascii_lowercase();
    if low.contains("serato") {
        (true, Some(format!("Serato DJ atom ({})", ident_str)))
    } else if low.contains("traktor") {
        (true, Some(format!("Traktor DJ atom ({})", ident_str)))
    } else if low.contains("replaygain") {
        (true, Some(format!("ReplayGain atom ({})", ident_str)))
    } else if low.ends_with(":itunnorm") || low.ends_with(":itunsmpb") {
        (true, Some(format!("Apple audio normalization ({})", ident_str)))
    } else {
        (false, None)
    }
}

pub fn read_mp4(ilst: &Ilst) -> (UnifiedMetadata, Vec<RawTagEntry>, Vec<String>) {
    let mut meta = UnifiedMetadata::default();
    let mut raw = Vec::new();
    let mut protected_summary = Vec::new();

    meta.title = get_text_atom(ilst, &fourcc("\u{00a9}nam"));
    meta.artist = get_text_atom(ilst, &fourcc("\u{00a9}ART"));
    meta.album = get_text_atom(ilst, &fourcc("\u{00a9}alb"));
    meta.album_artist = get_text_atom(ilst, &fourcc("aART"));
    meta.genre = get_text_atom(ilst, &fourcc("\u{00a9}gen"));

    if let Some(day) = get_text_atom(ilst, &fourcc("\u{00a9}day")) {
        meta.year = parse_year_from_date(&day);
        meta.release_date = Some(day);
    }

    let (tn, tt) = parse_pair_atom(ilst, &fourcc("trkn"));
    meta.track_number = tn;
    meta.total_tracks = tt;
    let (dn, dt) = parse_pair_atom(ilst, &fourcc("disk"));
    meta.disc_number = dn;
    meta.total_discs = dt;

    meta.comments = get_text_atom(ilst, &fourcc("\u{00a9}cmt"));
    meta.composer = get_text_atom(ilst, &fourcc("\u{00a9}wrt"));
    if let Some(atom) = ilst.get(&fourcc("cpil")) {
        for data in atom.data() {
            match data {
                AtomData::Bool(b) => meta.compilation = Some(*b),
                AtomData::SignedInteger(v) => meta.compilation = Some(*v != 0),
                AtomData::UnsignedInteger(v) => meta.compilation = Some(*v != 0),
                _ => {}
            }
        }
    }

    if let Some(atom) = ilst.get(&fourcc("tmpo")) {
        for data in atom.data() {
            match data {
                AtomData::SignedInteger(v) if *v > 0 => meta.bpm = Some(*v as f64),
                AtomData::UnsignedInteger(v) if *v > 0 => meta.bpm = Some(*v as f64),
                _ => {}
            }
        }
    }

    meta.musical_key = get_freeform_ci(ilst, "initialkey").or_else(|| get_freeform_ci(ilst, "key"));
    meta.grouping = get_text_atom(ilst, &fourcc("\u{00a9}grp"));
    meta.copyright = get_text_atom(ilst, &fourcc("cprt"));
    meta.lyrics = get_text_atom(ilst, &fourcc("\u{00a9}lyr"));

    meta.subtitle = get_freeform_ci(ilst, "SUBTITLE");
    meta.mix_name = get_freeform_ci(ilst, "MIXNAME");
    meta.track_version = get_freeform_ci(ilst, "VERSION");
    meta.remixer = get_freeform_ci(ilst, "REMIXER");
    meta.record_label = get_freeform_ci(ilst, "LABEL");
    meta.catalog_number = get_freeform_ci(ilst, "CATALOGNUMBER");
    meta.energy_level = get_freeform_ci(ilst, "ENERGYLEVEL").and_then(|s| s.parse().ok());
    meta.mood = get_freeform_ci(ilst, "MOOD");
    meta.rating = get_freeform_ci(ilst, "RATING").and_then(|s| resolve_rating_scale_100(&s));
    meta.custom_dj_tags = get_freeform_ci(ilst, "DJTAGS");
    meta.track_notes = get_freeform_ci(ilst, "TRACK_NOTES");
    meta.producer = get_freeform_ci(ilst, "PRODUCER");
    meta.lyricist = get_freeform_ci(ilst, "LYRICIST");
    meta.engineer = get_freeform_ci(ilst, "ENGINEER");
    meta.publisher = get_freeform_ci(ilst, "PUBLISHER");
    meta.isrc = get_freeform_ci(ilst, "ISRC");
    meta.barcode = get_freeform_ci(ilst, "BARCODE");
    meta.original_artist = get_freeform_ci(ilst, "ORIGINALARTIST");
    meta.original_album = get_freeform_ci(ilst, "ORIGINALALBUM");
    meta.original_release_date = get_freeform_ci(ilst, "ORIGINALDATE");
    meta.website = get_freeform_ci(ilst, "WEBSITE");
    meta.language = get_freeform_ci(ilst, "LANGUAGE");
    meta.musicbrainz_track_id = get_freeform_ci(ilst, "MusicBrainz Track Id");
    meta.musicbrainz_album_id = get_freeform_ci(ilst, "MusicBrainz Album Id");
    meta.musicbrainz_artist_id = get_freeform_ci(ilst, "MusicBrainz Artist Id");
    meta.synced_lyrics = get_freeform_ci(ilst, "SYNCEDLYRICS");

    for (idx, atom) in ilst.into_iter().enumerate() {
        let key_str = format_atom_ident(atom.ident());
        let (is_protected, protection_reason) = is_protected_mp4_ident(&key_str);
        if let Some(ref reason) = protection_reason {
            if !protected_summary.contains(reason) {
                protected_summary.push(reason.clone());
            }
        }

        let mut previews = Vec::new();
        let mut is_binary = false;
        let mut byte_size = 0usize;
        for d in atom.data() {
            match d {
                AtomData::UTF8(s) | AtomData::UTF16(s) => {
                    byte_size += s.len();
                    previews.push(s.clone());
                }
                AtomData::SignedInteger(n) => {
                    byte_size += 4;
                    previews.push(n.to_string());
                }
                AtomData::UnsignedInteger(n) => {
                    byte_size += 4;
                    previews.push(n.to_string());
                }
                AtomData::Bool(b) => {
                    byte_size += 1;
                    previews.push(b.to_string());
                }
                AtomData::Picture(pic) => {
                    is_binary = true;
                    byte_size += pic.data().len();
                    previews.push(format!("<image {} bytes>", pic.data().len()));
                }
                AtomData::Unknown { data, .. } => {
                    is_binary = true;
                    byte_size += data.len();
                    previews.push(format_hex_preview(data));
                }
            }
        }

        raw.push(RawTagEntry {
            uid: format!("mp4:{}:{}", idx, key_str),
            key: key_str.clone(),
            display_name: key_str,
            container: "MP4 ilst".to_string(),
            value_preview: previews.join(" | "),
            is_binary,
            is_protected,
            protection_reason,
            byte_size,
            editable: !is_binary && !is_protected,
        });
    }

    (meta, raw, protected_summary)
}

pub fn apply_mp4_patch(
    ilst: &mut Ilst,
    existing: &UnifiedMetadata,
    fields: &HashMap<String, PatchValue>,
    raw_mutations: &[RawTagMutation],
    artwork_op: &ArtworkUpdateOp,
    key_storage_notation: KeyNotation,
    warnings: &mut Vec<String>,
) -> AppResult<()> {
    let std_text = [
        ("title", "\u{00a9}nam"),
        ("artist", "\u{00a9}ART"),
        ("album", "\u{00a9}alb"),
        ("albumArtist", "aART"),
        ("genre", "\u{00a9}gen"),
        ("comments", "\u{00a9}cmt"),
        ("composer", "\u{00a9}wrt"),
        ("grouping", "\u{00a9}grp"),
        ("copyright", "cprt"),
        ("lyrics", "\u{00a9}lyr"),
    ];

    for (field_name, atom_code) in std_text {
        if let Some(patch) = fields.get(field_name) {
            let ident = fourcc(atom_code);
            match patch {
                PatchValue::Keep => {}
                PatchValue::Clear => {
                    let _ = ilst.remove(&ident);
                }
                PatchValue::Set { .. } => {
                    if let Some(s) = patch.as_str() {
                        if s.trim().is_empty() {
                            let _ = ilst.remove(&ident);
                        } else {
                            set_utf8_atom(ilst, ident, s.to_string());
                        }
                    }
                }
            }
        }
    }

    for &(field_name, ff_name) in FREEFORM_MAP {
        if let Some(patch) = fields.get(field_name) {
            let ident = freeform_ident(ff_name);
            match patch {
                PatchValue::Keep => {}
                PatchValue::Clear => {
                    let _ = ilst.remove(&ident);
                }
                PatchValue::Set { .. } => {
                    if let Some(s) = patch.as_str() {
                        if s.trim().is_empty() {
                            let _ = ilst.remove(&ident);
                        } else {
                            set_utf8_atom(ilst, ident, s.trim().to_string());
                        }
                    }
                }
            }
        }
    }

    if let Some(patch) = fields.get("compilation") {
        let ident = fourcc("cpil");
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = ilst.remove(&ident);
            }
            PatchValue::Set { .. } => {
                if let Some(b) = patch.as_bool() {
                    ilst.set_flag(ident, b);
                }
            }
        }
    }

    if let Some(patch) = fields.get("bpm") {
        let ident = fourcc("tmpo");
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = ilst.remove(&ident);
            }
            PatchValue::Set { .. } => {
                if let Some(bpm) = patch.as_f64() {
                    let rounded = bpm.round().clamp(1.0, 65535.0) as u32;
                    if (bpm - rounded as f64).abs() > 0.001 {
                        warnings.push(format!(
                            "MP4 tmpo requires integer BPM: rounded {:.2} to {}",
                            bpm, rounded
                        ));
                    }
                    ilst.replace_atom(Atom::new(ident, AtomData::UnsignedInteger(rounded)));
                }
            }
        }
    }

    if let Some(patch) = fields.get("musicalKey") {
        let ident = freeform_ident("initialkey");
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = ilst.remove(&ident);
            }
            PatchValue::Set { .. } => {
                if let Some(raw_key) = patch.as_str() {
                    let trimmed = raw_key.trim();
                    if trimmed.is_empty() {
                        let _ = ilst.remove(&ident);
                    } else {
                        set_utf8_atom(ilst, ident, format_key(trimmed, key_storage_notation));
                    }
                }
            }
        }
    }

    if let Some(patch) = fields.get("energyLevel") {
        let ident = freeform_ident("ENERGYLEVEL");
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = ilst.remove(&ident);
            }
            PatchValue::Set { .. } => {
                if let Some(e) = patch.as_u32() {
                    set_utf8_atom(ilst, ident, e.to_string());
                }
            }
        }
    }

    if let Some(patch) = fields.get("rating") {
        let ident = freeform_ident("RATING");
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                let _ = ilst.remove(&ident);
            }
            PatchValue::Set { .. } => {
                if let Some(stars) = patch.as_u8() {
                    if stars == 0 {
                        let _ = ilst.remove(&ident);
                    } else {
                        set_utf8_atom(ilst, ident, (stars.clamp(1, 5) * 20).to_string());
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
            let ident = fourcc("\u{00a9}day");
            if val.is_empty() {
                let _ = ilst.remove(&ident);
            } else {
                set_utf8_atom(ilst, ident, val);
            }
        }
    }

    if fields.contains_key("trackNumber") || fields.contains_key("totalTracks") {
        let n = match fields.get("trackNumber") {
            Some(PatchValue::Clear) => None,
            Some(p @ PatchValue::Set { .. }) => p.as_u32(),
            _ => existing.track_number,
        };
        let t = match fields.get("totalTracks") {
            Some(PatchValue::Clear) => None,
            Some(p @ PatchValue::Set { .. }) => p.as_u32(),
            _ => existing.total_tracks,
        };
        set_pair_atom(ilst, fourcc("trkn"), n, t);
    }

    if fields.contains_key("discNumber") || fields.contains_key("totalDiscs") {
        let n = match fields.get("discNumber") {
            Some(PatchValue::Clear) => None,
            Some(p @ PatchValue::Set { .. }) => p.as_u32(),
            _ => existing.disc_number,
        };
        let t = match fields.get("totalDiscs") {
            Some(PatchValue::Clear) => None,
            Some(p @ PatchValue::Set { .. }) => p.as_u32(),
            _ => existing.total_discs,
        };
        set_pair_atom(ilst, fourcc("disk"), n, t);
    }

    // Artwork
    match artwork_op.op.as_str() {
        "" | "keep" => {}
        "clearAll" => ilst.remove_pictures(),
        "setFront" => {
            if let Some(ref b64) = artwork_op.data_base64 {
                let mime = artwork_op.mime_type.as_deref().unwrap_or("image/jpeg");
                let pic_type = artwork_op
                    .picture_type
                    .map(Into::into)
                    .unwrap_or(lofty::picture::PictureType::CoverFront);
                let pic = build_lofty_picture(pic_type, mime, artwork_op.description.clone(), b64)?;
                ilst.remove_pictures();
                ilst.insert_picture(pic);
            }
        }
        "replaceAll" => {
            ilst.remove_pictures();
            if let Some(ref items) = artwork_op.items {
                for item in items {
                    let pic = build_lofty_picture(
                        item.picture_type.into(),
                        &item.mime_type,
                        item.description.clone(),
                        &item.data_base64,
                    )?;
                    ilst.insert_picture(pic);
                }
            }
        }
        "removeAt" => {
            if let Some(target_idx) = artwork_op.index {
                let remaining: Vec<Picture> = ilst
                    .pictures()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter(|(idx, _)| *idx != target_idx)
                    .map(|(_, p)| p.clone())
                    .collect();
                ilst.remove_pictures();
                for pic in remaining {
                    ilst.insert_picture(pic);
                }
            }
        }
        _ => {}
    }

    // Raw mutations
    for m in raw_mutations {
        let key = m.key.trim();
        let (is_prot, _) = is_protected_mp4_ident(key);
        if is_prot && !m.allow_protected {
            return Err(TagDeckError::ProtectedFrame(key.to_string()));
        }

        let ident = if let Some(rest) = key.strip_prefix("----:") {
            if let Some((mean, name)) = rest.split_once(':') {
                freeform_owned(mean.to_string(), name.to_string())
            } else {
                freeform_owned("com.apple.iTunes".to_string(), rest.to_string())
            }
        } else if key.len() == 4 {
            let b = key.as_bytes();
            AtomIdent::Fourcc([b[0], b[1], b[2], b[3]])
        } else {
            freeform_owned("com.apple.iTunes".to_string(), key.to_string())
        };

        match m.op.as_str() {
            "add" | "update" => {
                set_utf8_atom(ilst, ident, m.value.clone().unwrap_or_default());
            }
            "delete" => {
                let _ = ilst.remove(&ident);
            }
            _ => {}
        }
    }

    Ok(())
}

pub fn extract_mp4_pictures(ilst: &Ilst) -> Vec<&Picture> {
    ilst.pictures().into_iter().flatten().collect()
}
