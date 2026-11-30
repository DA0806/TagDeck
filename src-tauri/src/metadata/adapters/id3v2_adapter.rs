use std::borrow::Cow;
use std::collections::HashMap;

use lofty::id3::v2::{
    CommentFrame, ExtendedUrlFrame, Frame, FrameId, GeneralEncapsulatedObject,
    Id3v2Tag, Id3v2Version, PopularimeterFrame, SyncTextContentType, SynchronizedTextFrame,
    TextInformationFrame, TimestampFrame, TimestampFormat, UnsynchronizedTextFrame, UrlLinkFrame,
};
use lofty::picture::Picture;
use lofty::tag::items::Timestamp;
use lofty::TextEncoding;

use crate::errors::{AppResult, TagDeckError};
use crate::metadata::artwork::build_lofty_picture;
use crate::metadata::key_notation::format_key;
use crate::models::settings::KeyNotation;
use crate::models::tags::{
    ArtworkUpdateOp, PatchValue, RawTagEntry, RawTagMutation, UnifiedMetadata,
};

use super::{
    apply_bool_string, clean_opt, format_hex_preview, format_pairs_to_lrc, parse_lrc_to_pairs,
    parse_pair, parse_year_from_date, set_or_clear_pair,
};

const STANDARD_TEXT_FRAMES: &[(&str, &str)] = &[
    ("title", "TIT2"),
    ("artist", "TPE1"),
    ("album", "TALB"),
    ("albumArtist", "TPE2"),
    ("genre", "TCON"),
    ("subtitle", "TIT3"),
    ("composer", "TCOM"),
    ("compilation", "TCMP"),
    ("remixer", "TPE4"),
    ("grouping", "TIT1"),
    ("lyricist", "TEXT"),
    ("copyright", "TCOP"),
    ("isrc", "TSRC"),
    ("originalArtist", "TOPE"),
    ("originalAlbum", "TOAL"),
    ("language", "TLAN"),
];

const USER_TEXT_FRAMES: &[(&str, &str)] = &[
    ("mixName", "MIXNAME"),
    ("trackVersion", "VERSION"),
    ("catalogNumber", "CATALOGNUMBER"),
    ("energyLevel", "ENERGYLEVEL"),
    ("customDjTags", "DJTAGS"),
    ("trackNotes", "TRACK_NOTES"),
    ("producer", "PRODUCER"),
    ("engineer", "ENGINEER"),
    ("barcode", "BARCODE"),
    ("musicbrainzTrackId", "MusicBrainz Release Track Id"),
    ("musicbrainzAlbumId", "MusicBrainz Album Id"),
    ("musicbrainzArtistId", "MusicBrainz Artist Id"),
];

fn popm_byte_to_stars(val: u8) -> Option<u8> {
    if val == 0 {
        None
    } else if val < 32 {
        Some(1)
    } else if val < 96 {
        Some(2)
    } else if val < 160 {
        Some(3)
    } else if val < 224 {
        Some(4)
    } else {
        Some(5)
    }
}

fn stars_to_popm_byte(stars: u8) -> u8 {
    match stars {
        0 => 0,
        1 => 1,
        2 => 64,
        3 => 128,
        4 => 196,
        _ => 255,
    }
}

pub fn id3_version_label(v: Id3v2Version) -> &'static str {
    match v {
        Id3v2Version::V2 => "v2.2",
        Id3v2Version::V3 => "v2.3",
        Id3v2Version::V4 => "v2.4",
    }
}

pub fn inspect_protection(frame: &Frame<'_>) -> (bool, Option<String>) {
    match frame {
        Frame::Private(priv_frame) => {
            let reason = if priv_frame.owner.to_ascii_lowercase().contains("traktor") {
                format!("Traktor proprietary frame ({})", priv_frame.owner)
            } else if priv_frame.owner.to_ascii_lowercase().contains("serato") {
                format!("Serato proprietary frame ({})", priv_frame.owner)
            } else {
                format!("Private binary frame ({})", priv_frame.owner)
            };
            (true, Some(reason))
        }
        Frame::UniqueFileIdentifier(ufid) => {
            (true, Some(format!("Unique File Identifier ({})", ufid.owner)))
        }
        Frame::RelativeVolumeAdjustment(_) => {
            (true, Some("ID3v2 Relative Volume Adjustment (RVA2)".to_string()))
        }
        Frame::EventTimingCodes(_) => {
            (true, Some("ID3v2 Event Timing Codes (ETCO)".to_string()))
        }
        Frame::Ownership(_) => (true, Some("ID3v2 Ownership frame (OWNE)".to_string())),
        Frame::UserText(txxx) => {
            let desc = txxx.description.to_ascii_uppercase();
            if desc.starts_with("REPLAYGAIN_") {
                (true, Some(format!("ReplayGain metadata (TXXX:{})", txxx.description)))
            } else if desc.starts_with("SERATO") || desc.starts_with("TRAKTOR") {
                (true, Some(format!("DJ analysis frame (TXXX:{})", txxx.description)))
            } else {
                (false, None)
            }
        }
        Frame::Comment(comm) => {
            let desc = comm.description.as_str();
            if desc.eq_ignore_ascii_case("iTunNORM") || desc.eq_ignore_ascii_case("iTunSMPB") {
                (true, Some(format!("Apple audio normalization ({})", desc)))
            } else {
                (false, None)
            }
        }
        Frame::Binary(bin) => {
            let id = bin.id().as_str();
            if id == "GEOB" {
                if let Ok(geob) = GeneralEncapsulatedObject::parse(&bin.data, bin.flags()) {
                    let desc = geob.descriptor.unwrap_or_default();
                    let reason = if desc.to_ascii_lowercase().contains("serato") {
                        format!("Serato DJ data (GEOB: {})", desc)
                    } else if desc.to_ascii_lowercase().contains("traktor") {
                        format!("Traktor DJ data (GEOB: {})", desc)
                    } else {
                        format!("Encapsulated binary object (GEOB: {})", desc)
                    };
                    return (true, Some(reason));
                }
                (true, Some("Encapsulated binary object (GEOB)".to_string()))
            } else if id == "SYLT" {
                (false, None)
            } else {
                (true, Some(format!("Protected binary frame ({})", id)))
            }
        }
        _ => (false, None),
    }
}

pub fn read_id3v2(tag: &Id3v2Tag) -> (UnifiedMetadata, Vec<RawTagEntry>, Vec<String>) {
    let mut meta = UnifiedMetadata::default();
    let mut raw = Vec::new();
    let mut protected_summary = Vec::new();

    meta.title = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TIT2"))));
    meta.artist = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TPE1"))));
    meta.album = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TALB"))));
    meta.album_artist = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TPE2"))));
    meta.genre = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TCON"))));
    meta.subtitle = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TIT3"))));
    meta.composer = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TCOM"))));
    meta.compilation = apply_bool_string(tag.get_text(&FrameId::Valid(Cow::Borrowed("TCMP"))));

    let raw_date = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TDRC"))))
        .or_else(|| clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TYER")))));
    if let Some(ref d) = raw_date {
        meta.year = parse_year_from_date(d);
        meta.release_date = Some(d.clone());
    }

    if let Some(trck) = tag.get_text(&FrameId::Valid(Cow::Borrowed("TRCK"))) {
        let (n, t) = parse_pair(trck);
        meta.track_number = n;
        meta.total_tracks = t;
    }
    if let Some(tpos) = tag.get_text(&FrameId::Valid(Cow::Borrowed("TPOS"))) {
        let (n, t) = parse_pair(tpos);
        meta.disc_number = n;
        meta.total_discs = t;
    }

    // Standard empty-description comment (never reads iTunNORM/iTunSMPB as user comment)
    for comm in tag.comments() {
        if comm.description.is_empty() && !comm.content.trim().is_empty() {
            meta.comments = Some(comm.content.clone());
            break;
        }
    }

    if let Some(bpm_str) = tag.get_text(&FrameId::Valid(Cow::Borrowed("TBPM"))) {
        if let Ok(bpm) = bpm_str.trim().replace(',', ".").parse::<f64>() {
            if bpm > 0.0 {
                meta.bpm = Some(bpm);
            }
        }
    }
    meta.musical_key = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TKEY"))));
    meta.mix_name = clean_opt(tag.get_user_text("MIXNAME"));
    meta.track_version = clean_opt(tag.get_user_text("VERSION"));
    meta.remixer = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TPE4"))));
    let pub_text = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TPUB"))));
    meta.record_label = pub_text.clone();
    meta.publisher = pub_text;
    meta.catalog_number = clean_opt(tag.get_user_text("CATALOGNUMBER"));
    meta.energy_level = tag
        .get_user_text("ENERGYLEVEL")
        .and_then(|s| s.trim().parse::<u8>().ok());
    meta.mood = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TMOO"))))
        .or_else(|| clean_opt(tag.get_user_text("MOOD")));
    meta.grouping = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TIT1"))))
        .or_else(|| clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("GRP1")))));
    meta.custom_dj_tags = clean_opt(tag.get_user_text("DJTAGS"));
    meta.track_notes = clean_opt(tag.get_user_text("TRACK_NOTES"));

    meta.producer = clean_opt(tag.get_user_text("PRODUCER"));
    meta.lyricist = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TEXT"))));
    meta.engineer = clean_opt(tag.get_user_text("ENGINEER"));
    meta.copyright = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TCOP"))));
    meta.isrc = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TSRC"))));
    meta.barcode = clean_opt(tag.get_user_text("BARCODE"));
    meta.original_artist = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TOPE"))));
    meta.original_album = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TOAL"))));
    meta.original_release_date = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TDOR"))))
        .or_else(|| clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TORY")))));
    meta.language = clean_opt(tag.get_text(&FrameId::Valid(Cow::Borrowed("TLAN"))));
    meta.musicbrainz_track_id = clean_opt(tag.get_user_text("MusicBrainz Release Track Id"));
    meta.musicbrainz_album_id = clean_opt(tag.get_user_text("MusicBrainz Album Id"));
    meta.musicbrainz_artist_id = clean_opt(tag.get_user_text("MusicBrainz Artist Id"));

    if let Some(uslt) = tag.unsync_text().next() {
        meta.lyrics = clean_opt(Some(&uslt.content));
    }

    for (idx, frame) in tag.into_iter().enumerate() {
        let id = frame.id_str().to_string();
        let (is_protected, protection_reason) = inspect_protection(frame);
        if let Some(ref reason) = protection_reason {
            if !protected_summary.contains(reason) {
                protected_summary.push(reason.clone());
            }
        }

        match frame {
            Frame::Popularimeter(popm) => {
                if meta.rating.is_none() {
                    meta.rating = popm_byte_to_stars(popm.rating);
                }
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:POPM:{}", idx, popm.email),
                    key: "POPM".to_string(),
                    display_name: format!("POPM ({})", popm.email),
                    container: "ID3v2".to_string(),
                    value_preview: format!("rating={}, plays={}", popm.rating, popm.counter),
                    is_binary: false,
                    is_protected: false,
                    protection_reason: None,
                    byte_size: popm.email.len() + 9,
                    editable: false,
                });
            }
            Frame::Url(url_frame) => {
                if id == "WOAR" && meta.website.is_none() {
                    meta.website = clean_opt(Some(url_frame.url()));
                }
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:{}", idx, id),
                    key: id.clone(),
                    display_name: id,
                    container: "ID3v2".to_string(),
                    value_preview: url_frame.url().to_string(),
                    is_binary: false,
                    is_protected: false,
                    protection_reason: None,
                    byte_size: url_frame.url().len(),
                    editable: true,
                });
            }
            Frame::UserUrl(wxxx) => {
                if meta.website.is_none() {
                    meta.website = clean_opt(Some(&wxxx.content));
                }
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:WXXX:{}", idx, wxxx.description),
                    key: format!("WXXX:{}", wxxx.description),
                    display_name: format!("WXXX ({})", wxxx.description),
                    container: "ID3v2".to_string(),
                    value_preview: wxxx.content.clone(),
                    is_binary: false,
                    is_protected: false,
                    protection_reason: None,
                    byte_size: wxxx.description.len() + wxxx.content.len(),
                    editable: true,
                });
            }
            Frame::Text(t) => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:{}", idx, id),
                    key: id.clone(),
                    display_name: id,
                    container: "ID3v2".to_string(),
                    value_preview: t.value.clone(),
                    is_binary: false,
                    is_protected,
                    protection_reason,
                    byte_size: t.value.len(),
                    editable: !is_protected,
                });
            }
            Frame::UserText(txxx) => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:TXXX:{}", idx, txxx.description),
                    key: format!("TXXX:{}", txxx.description),
                    display_name: format!("TXXX ({})", txxx.description),
                    container: "ID3v2".to_string(),
                    value_preview: txxx.content.clone(),
                    is_binary: false,
                    is_protected,
                    protection_reason,
                    byte_size: txxx.description.len() + txxx.content.len(),
                    editable: !is_protected,
                });
            }
            Frame::Comment(comm) => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:COMM:{}", idx, comm.description),
                    key: if comm.description.is_empty() {
                        "COMM".to_string()
                    } else {
                        format!("COMM:{}", comm.description)
                    },
                    display_name: if comm.description.is_empty() {
                        "COMM".to_string()
                    } else {
                        format!("COMM ({})", comm.description)
                    },
                    container: "ID3v2".to_string(),
                    value_preview: comm.content.clone(),
                    is_binary: false,
                    is_protected,
                    protection_reason,
                    byte_size: comm.content.len(),
                    editable: !is_protected,
                });
            }
            Frame::UnsynchronizedText(uslt) => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:USLT:{}", idx, uslt.description),
                    key: "USLT".to_string(),
                    display_name: if uslt.description.is_empty() {
                        "USLT".to_string()
                    } else {
                        format!("USLT ({})", uslt.description)
                    },
                    container: "ID3v2".to_string(),
                    value_preview: uslt.content.chars().take(120).collect(),
                    is_binary: false,
                    is_protected: false,
                    protection_reason: None,
                    byte_size: uslt.content.len(),
                    editable: false,
                });
            }
            Frame::Timestamp(ts) => {
                let s = ts.timestamp.to_string();
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:{}", idx, id),
                    key: id.clone(),
                    display_name: id,
                    container: "ID3v2".to_string(),
                    value_preview: s.clone(),
                    is_binary: false,
                    is_protected: false,
                    protection_reason: None,
                    byte_size: s.len(),
                    editable: true,
                });
            }
            Frame::Picture(apic) => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:APIC:{:?}", idx, apic.picture.pic_type()),
                    key: "APIC".to_string(),
                    display_name: format!("APIC ({:?})", apic.picture.pic_type()),
                    container: "ID3v2".to_string(),
                    value_preview: format!("<image {} bytes>", apic.picture.data().len()),
                    is_binary: true,
                    is_protected: false,
                    protection_reason: None,
                    byte_size: apic.picture.data().len(),
                    editable: false,
                });
            }
            Frame::Private(priv_frame) => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:PRIV:{}", idx, priv_frame.owner),
                    key: format!("PRIV:{}", priv_frame.owner),
                    display_name: format!("PRIV ({})", priv_frame.owner),
                    container: "ID3v2".to_string(),
                    value_preview: format_hex_preview(&priv_frame.private_data),
                    is_binary: true,
                    is_protected,
                    protection_reason,
                    byte_size: priv_frame.private_data.len(),
                    editable: false,
                });
            }
            Frame::UniqueFileIdentifier(ufid) => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:UFID:{}", idx, ufid.owner),
                    key: format!("UFID:{}", ufid.owner),
                    display_name: format!("UFID ({})", ufid.owner),
                    container: "ID3v2".to_string(),
                    value_preview: format_hex_preview(&ufid.identifier),
                    is_binary: true,
                    is_protected,
                    protection_reason,
                    byte_size: ufid.identifier.len(),
                    editable: false,
                });
            }
            Frame::Binary(bin) => {
                if id == "SYLT" {
                    if let Ok(sylt) = SynchronizedTextFrame::parse(&bin.data, bin.flags()) {
                        let lrc = format_pairs_to_lrc(&sylt.content);
                        if meta.synced_lyrics.is_none() && !lrc.is_empty() {
                            meta.synced_lyrics = Some(lrc.clone());
                        }
                        raw.push(RawTagEntry {
                            uid: format!("id3:{}:SYLT", idx),
                            key: "SYLT".to_string(),
                            display_name: "SYLT (Synchronized Lyrics)".to_string(),
                            container: "ID3v2".to_string(),
                            value_preview: lrc.chars().take(120).collect(),
                            is_binary: false,
                            is_protected: false,
                            protection_reason: None,
                            byte_size: bin.data.len(),
                            editable: false,
                        });
                        continue;
                    }
                }
                let display = if id == "GEOB" {
                    if let Ok(geob) = GeneralEncapsulatedObject::parse(&bin.data, bin.flags()) {
                        format!("GEOB ({})", geob.descriptor.unwrap_or_else(|| "Binary".to_string()))
                    } else {
                        "GEOB".to_string()
                    }
                } else {
                    id.clone()
                };
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:{}", idx, display),
                    key: id,
                    display_name: display,
                    container: "ID3v2".to_string(),
                    value_preview: format_hex_preview(&bin.data),
                    is_binary: true,
                    is_protected,
                    protection_reason,
                    byte_size: bin.data.len(),
                    editable: false,
                });
            }
            Frame::KeyValue(kv) => {
                let preview = kv
                    .key_value_pairs
                    .iter()
                    .map(|(k, v)| format!("{}={}", k, v))
                    .collect::<Vec<_>>()
                    .join("; ");
                if meta.producer.is_none() {
                    for (k, v) in &kv.key_value_pairs {
                        if k.eq_ignore_ascii_case("producer") {
                            meta.producer = clean_opt(Some(v));
                        }
                    }
                }
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:{}", idx, id),
                    key: id.clone(),
                    display_name: id,
                    container: "ID3v2".to_string(),
                    value_preview: preview.clone(),
                    is_binary: false,
                    is_protected: false,
                    protection_reason: None,
                    byte_size: preview.len(),
                    editable: false,
                });
            }
            _ => {
                raw.push(RawTagEntry {
                    uid: format!("id3:{}:{}", idx, id),
                    key: id.clone(),
                    display_name: id,
                    container: "ID3v2".to_string(),
                    value_preview: "<structured frame>".to_string(),
                    is_binary: true,
                    is_protected,
                    protection_reason,
                    byte_size: 0,
                    editable: false,
                });
            }
        }
    }

    (meta, raw, protected_summary)
}

fn set_text_frame(tag: &mut Id3v2Tag, id: &'static str, value: String) {
    let frame_id = FrameId::Valid(Cow::Borrowed(id));
    let frame = Frame::Text(TextInformationFrame::new(
        frame_id,
        TextEncoding::UTF8,
        value,
    ));
    let _ = tag.insert(frame);
}

fn remove_frame(tag: &mut Id3v2Tag, id: &'static str) {
    let frame_id = FrameId::Valid(Cow::Borrowed(id));
    let _ = tag.remove(&frame_id);
}

pub fn apply_id3v2_patch(
    tag: &mut Id3v2Tag,
    existing: &UnifiedMetadata,
    fields: &HashMap<String, PatchValue>,
    raw_mutations: &[RawTagMutation],
    artwork_op: &ArtworkUpdateOp,
    key_storage_notation: KeyNotation,
) -> AppResult<()> {
    for &(field_name, frame_id) in STANDARD_TEXT_FRAMES {
        if let Some(patch) = fields.get(field_name) {
            match patch {
                PatchValue::Keep => {}
                PatchValue::Clear => remove_frame(tag, frame_id),
                PatchValue::Set { .. } => {
                    if field_name == "compilation" {
                        if let Some(b) = patch.as_bool() {
                            set_text_frame(tag, frame_id, if b { "1" } else { "0" }.to_string());
                        }
                    } else if let Some(s) = patch.as_str() {
                        let trimmed = s.trim();
                        if trimmed.is_empty() {
                            remove_frame(tag, frame_id);
                        } else {
                            set_text_frame(tag, frame_id, trimmed.to_string());
                        }
                    }
                }
            }
        }
    }

    for &(field_name, desc) in USER_TEXT_FRAMES {
        if let Some(patch) = fields.get(field_name) {
            match patch {
                PatchValue::Keep => {}
                PatchValue::Clear => {
                    let _ = tag.remove_user_text(desc);
                }
                PatchValue::Set { .. } => {
                    let text_val = patch
                        .as_str()
                        .map(|s| s.trim().to_string())
                        .or_else(|| patch.as_u32().map(|n| n.to_string()))
                        .unwrap_or_default();
                    if text_val.is_empty() {
                        let _ = tag.remove_user_text(desc);
                    } else {
                        let _ = tag.insert_user_text(desc.to_string(), text_val);
                    }
                }
            }
        }
    }

    // BPM
    if let Some(patch) = fields.get("bpm") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => remove_frame(tag, "TBPM"),
            PatchValue::Set { .. } => {
                if let Some(bpm) = patch.as_f64() {
                    let formatted = if (bpm.fract()).abs() < 1e-6 {
                        format!("{}", bpm.round() as u32)
                    } else {
                        format!("{:.2}", bpm).trim_end_matches('0').trim_end_matches('.').to_string()
                    };
                    set_text_frame(tag, "TBPM", formatted);
                }
            }
        }
    }

    // Musical Key — formatted cleanly into user's chosen storage notation without duplicating tags
    if let Some(patch) = fields.get("musicalKey") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => remove_frame(tag, "TKEY"),
            PatchValue::Set { .. } => {
                if let Some(raw_key) = patch.as_str() {
                    let trimmed = raw_key.trim();
                    if trimmed.is_empty() {
                        remove_frame(tag, "TKEY");
                    } else {
                        set_text_frame(tag, "TKEY", format_key(trimmed, key_storage_notation));
                    }
                }
            }
        }
    }

    // Record Label / Publisher (both map to TPUB in ID3v2)
    let label_patch = fields.get("recordLabel");
    let pub_patch = fields.get("publisher");
    if let Some(patch) = label_patch.or(pub_patch) {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => remove_frame(tag, "TPUB"),
            PatchValue::Set { .. } => {
                if let Some(s) = patch.as_str() {
                    if s.trim().is_empty() {
                        remove_frame(tag, "TPUB");
                    } else {
                        set_text_frame(tag, "TPUB", s.trim().to_string());
                    }
                }
            }
        }
    }

    // Mood -> TMOO
    if let Some(patch) = fields.get("mood") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                remove_frame(tag, "TMOO");
                let _ = tag.remove_user_text("MOOD");
            }
            PatchValue::Set { .. } => {
                if let Some(s) = patch.as_str() {
                    if s.trim().is_empty() {
                        remove_frame(tag, "TMOO");
                    } else {
                        set_text_frame(tag, "TMOO", s.trim().to_string());
                    }
                }
            }
        }
    }

    // Year & Release Date -> TDRC (and TYER cleaned if cleared)
    let year_patch = fields.get("year");
    let date_patch = fields.get("releaseDate");
    if year_patch.is_some() || date_patch.is_some() {
        let resolved = match date_patch {
            Some(PatchValue::Set { .. }) => date_patch.and_then(|p| p.as_str()).map(|s| s.trim().to_string()),
            Some(PatchValue::Clear) => Some(String::new()),
            _ => None,
        }
        .or_else(|| match year_patch {
            Some(PatchValue::Set { .. }) => year_patch.and_then(|p| p.as_u32()).map(|y| y.to_string()),
            Some(PatchValue::Clear) => Some(String::new()),
            _ => None,
        });

        if let Some(val) = resolved {
            if val.is_empty() {
                remove_frame(tag, "TDRC");
                remove_frame(tag, "TYER");
            } else if let Ok(ts) = val.parse::<Timestamp>() {
                let _ = tag.insert(Frame::Timestamp(TimestampFrame::new(
                    FrameId::Valid(Cow::Borrowed("TDRC")),
                    TextEncoding::UTF8,
                    ts,
                )));
                remove_frame(tag, "TYER");
            } else {
                set_text_frame(tag, "TDRC", val);
            }
        }
    }

    // Original Release Date -> TDOR
    if let Some(patch) = fields.get("originalReleaseDate") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                remove_frame(tag, "TDOR");
                remove_frame(tag, "TORY");
            }
            PatchValue::Set { .. } => {
                if let Some(s) = patch.as_str() {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        remove_frame(tag, "TDOR");
                    } else if let Ok(ts) = trimmed.parse::<Timestamp>() {
                        let _ = tag.insert(Frame::Timestamp(TimestampFrame::new(
                            FrameId::Valid(Cow::Borrowed("TDOR")),
                            TextEncoding::UTF8,
                            ts,
                        )));
                    } else {
                        set_text_frame(tag, "TDOR", trimmed.to_string());
                    }
                }
            }
        }
    }

    // Track number / Total tracks -> TRCK
    if let Some(pair_opt) = set_or_clear_pair(
        existing.track_number,
        existing.total_tracks,
        fields.get("trackNumber"),
        fields.get("totalTracks"),
    ) {
        match pair_opt {
            Some(val) => set_text_frame(tag, "TRCK", val),
            None => remove_frame(tag, "TRCK"),
        }
    }

    // Disc number / Total discs -> TPOS
    if let Some(pair_opt) = set_or_clear_pair(
        existing.disc_number,
        existing.total_discs,
        fields.get("discNumber"),
        fields.get("totalDiscs"),
    ) {
        match pair_opt {
            Some(val) => set_text_frame(tag, "TPOS", val),
            None => remove_frame(tag, "TPOS"),
        }
    }

    // Comments -> COMM with empty description (never touches iTunNORM / iTunSMPB)
    if let Some(patch) = fields.get("comments") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                tag.retain(|f| {
                    !matches!(f, Frame::Comment(c) if c.description.is_empty())
                });
            }
            PatchValue::Set { .. } => {
                if let Some(s) = patch.as_str() {
                    tag.retain(|f| {
                        !matches!(f, Frame::Comment(c) if c.description.is_empty())
                    });
                    if !s.trim().is_empty() {
                        let _ = tag.insert(Frame::Comment(CommentFrame::new(
                            TextEncoding::UTF8,
                            *b"eng",
                            String::new(),
                            s.to_string(),
                        )));
                    }
                }
            }
        }
    }

    // Website -> WOAR (fallback WXXX if non-Latin1)
    if let Some(patch) = fields.get("website") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => {
                remove_frame(tag, "WOAR");
            }
            PatchValue::Set { .. } => {
                if let Some(s) = patch.as_str() {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        remove_frame(tag, "WOAR");
                    } else if trimmed.is_ascii() {
                        let _ = tag.insert(Frame::Url(UrlLinkFrame::new(
                            FrameId::Valid(Cow::Borrowed("WOAR")),
                            trimmed.to_string(),
                        )));
                    } else {
                        let _ = tag.insert(Frame::UserUrl(ExtendedUrlFrame::new(
                            TextEncoding::UTF8,
                            "Website".to_string(),
                            trimmed.to_string(),
                        )));
                    }
                }
            }
        }
    }

    // Rating -> POPM (preserving existing email & play counter!)
    if let Some(patch) = fields.get("rating") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => remove_frame(tag, "POPM"),
            PatchValue::Set { .. } => {
                if let Some(stars) = patch.as_u8() {
                    if stars == 0 {
                        remove_frame(tag, "POPM");
                    } else {
                        let existing_popm = (&*tag).into_iter().find_map(|f| match f {
                            Frame::Popularimeter(p) => Some((p.email.clone(), p.counter)),
                            _ => None,
                        });
                        let (email, counter) =
                            existing_popm.unwrap_or_else(|| ("TagDeck".to_string(), 0));
                        let _ = tag.insert(Frame::Popularimeter(PopularimeterFrame::new(
                            email,
                            stars_to_popm_byte(stars),
                            counter,
                        )));
                    }
                }
            }
        }
    }

    // Lyrics -> USLT
    if let Some(patch) = fields.get("lyrics") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => remove_frame(tag, "USLT"),
            PatchValue::Set { .. } => {
                if let Some(s) = patch.as_str() {
                    if s.trim().is_empty() {
                        remove_frame(tag, "USLT");
                    } else {
                        let _ = tag.insert(Frame::UnsynchronizedText(UnsynchronizedTextFrame::new(
                            TextEncoding::UTF8,
                            *b"eng",
                            String::new(),
                            s.to_string(),
                        )));
                    }
                }
            }
        }
    }

    // Synced Lyrics -> SYLT (using BinaryFrame serialization of SynchronizedTextFrame)
    if let Some(patch) = fields.get("syncedLyrics") {
        match patch {
            PatchValue::Keep => {}
            PatchValue::Clear => remove_frame(tag, "SYLT"),
            PatchValue::Set { .. } => {
                if let Some(s) = patch.as_str() {
                    if s.trim().is_empty() {
                        remove_frame(tag, "SYLT");
                    } else {
                        let pairs = parse_lrc_to_pairs(s);
                        let sylt = SynchronizedTextFrame::new(
                            TextEncoding::UTF8,
                            *b"eng",
                            TimestampFormat::MS,
                            SyncTextContentType::Lyrics,
                            None,
                            pairs,
                        );
                        if let Ok(bytes) = sylt.as_bytes() {
                            let _ = tag.insert(Frame::Binary(lofty::id3::v2::BinaryFrame::new(
                                FrameId::Valid(Cow::Borrowed("SYLT")),
                                bytes,
                            )));
                        }
                    }
                }
            }
        }
    }

    // Artwork mutations
    apply_id3v2_artwork(tag, artwork_op)?;

    // Raw tag mutations (always honoring protected frames)
    apply_id3v2_raw_mutations(tag, raw_mutations)?;

    Ok(())
}

fn apply_id3v2_artwork(tag: &mut Id3v2Tag, op: &ArtworkUpdateOp) -> AppResult<()> {
    match op.op.as_str() {
        "" | "keep" => {}
        "clearAll" => {
            let fid = FrameId::Valid(Cow::Borrowed("APIC"));
            let _ = tag.remove(&fid);
        }
        "setFront" => {
            if let Some(ref b64) = op.data_base64 {
                let mime = op.mime_type.as_deref().unwrap_or("image/jpeg");
                let pic_type = op
                    .picture_type
                    .map(Into::into)
                    .unwrap_or(lofty::picture::PictureType::CoverFront);
                let pic = build_lofty_picture(pic_type, mime, op.description.clone(), b64)?;
                tag.remove_picture_type(pic_type);
                let _ = tag.insert_picture(pic);
            }
        }
        "replaceAll" => {
            let fid = FrameId::Valid(Cow::Borrowed("APIC"));
            let _ = tag.remove(&fid);
            if let Some(ref items) = op.items {
                for item in items {
                    let pic = build_lofty_picture(
                        item.picture_type.into(),
                        &item.mime_type,
                        item.description.clone(),
                        &item.data_base64,
                    )?;
                    let _ = tag.insert_picture(pic);
                }
            }
        }
        "removeAt" => {
            if let Some(target_idx) = op.index {
                let mut current = 0usize;
                tag.retain(|f| {
                    if matches!(f, Frame::Picture(_)) {
                        let keep = current != target_idx;
                        current += 1;
                        keep
                    } else {
                        true
                    }
                });
            }
        }
        _ => {}
    }
    Ok(())
}

fn apply_id3v2_raw_mutations(tag: &mut Id3v2Tag, mutations: &[RawTagMutation]) -> AppResult<()> {
    for m in mutations {
        match m.op.as_str() {
            "add" | "update" => {
                let val = m.value.clone().unwrap_or_default();
                let key = m.key.trim();
                if let Some(desc) = key.strip_prefix("TXXX:") {
                    let _ = tag.insert_user_text(desc.to_string(), val);
                } else if key.len() == 4 && key.starts_with('T') && key.is_ascii() {
                    let owned_id = FrameId::Valid(Cow::Owned(key.to_ascii_uppercase()));
                    let _ = tag.insert(Frame::Text(TextInformationFrame::new(
                        owned_id,
                        TextEncoding::UTF8,
                        val,
                    )));
                } else if key.eq_ignore_ascii_case("COMM") {
                    let _ = tag.insert(Frame::Comment(CommentFrame::new(
                        TextEncoding::UTF8,
                        *b"eng",
                        String::new(),
                        val,
                    )));
                } else if let Some(desc) = key.strip_prefix("COMM:") {
                    if (desc.eq_ignore_ascii_case("iTunNORM") || desc.eq_ignore_ascii_case("iTunSMPB"))
                        && !m.allow_protected
                    {
                        return Err(TagDeckError::ProtectedFrame(key.to_string()));
                    }
                    let _ = tag.insert(Frame::Comment(CommentFrame::new(
                        TextEncoding::UTF8,
                        *b"eng",
                        desc.to_string(),
                        val,
                    )));
                } else {
                    // Arbitrary custom key stored safely in TXXX:<key>
                    let _ = tag.insert_user_text(key.to_string(), val);
                }
            }
            "delete" => {
                let key = m.key.trim();
                let is_protected_key = key.starts_with("GEOB")
                    || key.starts_with("PRIV")
                    || key.starts_with("UFID")
                    || key.starts_with("RVA2")
                    || key.starts_with("ETCO")
                    || key.to_ascii_uppercase().contains("REPLAYGAIN")
                    || key.eq_ignore_ascii_case("COMM:iTunNORM")
                    || key.eq_ignore_ascii_case("COMM:iTunSMPB");

                if is_protected_key && !m.allow_protected {
                    return Err(TagDeckError::ProtectedFrame(key.to_string()));
                }

                if let Some(desc) = key.strip_prefix("TXXX:") {
                    let _ = tag.remove_user_text(desc);
                } else if let Some(desc) = key.strip_prefix("COMM:") {
                    tag.retain(|f| !matches!(f, Frame::Comment(c) if c.description == desc));
                } else if let Some(owner) = key.strip_prefix("PRIV:") {
                    tag.retain(|f| !matches!(f, Frame::Private(p) if p.owner == owner));
                } else if let Some(owner) = key.strip_prefix("UFID:") {
                    tag.retain(|f| !matches!(f, Frame::UniqueFileIdentifier(u) if u.owner == owner));
                } else if key.len() == 4 && key.is_ascii() {
                    let fid = FrameId::Valid(Cow::Owned(key.to_ascii_uppercase()));
                    let _ = tag.remove(&fid);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn extract_id3v2_pictures(tag: &Id3v2Tag) -> Vec<&Picture> {
    tag.into_iter()
        .filter_map(|f| match f {
            Frame::Picture(apic) => Some(&apic.picture),
            _ => None,
        })
        .collect()
}
