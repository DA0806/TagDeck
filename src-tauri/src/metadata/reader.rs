use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use base64::Engine;
use lofty::aac::AacFile;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType};
use lofty::flac::FlacFile;
use lofty::iff::aiff::AiffFile;
use lofty::iff::wav::WavFile;
use lofty::mp4::{Mp4Codec, Mp4File};
use lofty::mpeg::MpegFile;
use lofty::ogg::{OpusFile, VorbisFile};
use lofty::picture::Picture;
use lofty::probe::Probe;
use uuid::Uuid;

use crate::errors::{AppResult, TagDeckError};
use crate::metadata::adapters::{
    aac_adts_adapter::read_adts_aac,
    id3v2_adapter::{extract_id3v2_pictures, id3_version_label, read_id3v2},
    mp4_adapter::{extract_mp4_pictures, read_mp4},
    riff_aiff_adapter::{read_aiff_text_fallback, read_riff_info_fallback},
    vorbis_adapter::{pictures_from_storage, read_vorbis},
};
use crate::metadata::artwork::{create_thumbnail_data_url, image_dimensions, mime_to_str};
use crate::metadata::validation::modified_ms;
use crate::models::tags::{ArtworkItem, AudioFormat, PictureTypeName, UnifiedMetadata};
use crate::models::track::{AudioProperties, TrackRecord, TrackStatusKind};

pub fn is_supported_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp3" | "flac" | "wav" | "aiff" | "aif" | "m4a" | "mp4" | "ogg" | "oga" | "opus" | "aac"
    )
}

pub fn read_track_record(path: &Path, existing_id: Option<String>) -> TrackRecord {
    let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();
    let folder_path = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let fs_meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(err) => {
            return corrupted_record(
                id,
                path,
                file_name,
                folder_path,
                extension,
                format!("Cannot read file metadata: {}", err),
            );
        }
    };

    let is_read_only = fs_meta.permissions().readonly();
    let file_size_bytes = fs_meta.len();
    let mod_ms = modified_ms(path).unwrap_or(0);

    match read_concrete_track(path, &extension, file_size_bytes, mod_ms, is_read_only) {
        Ok(mut record) => {
            record.id = id;
            record.file_name = file_name;
            record.folder_path = folder_path;
            record.extension = extension;
            if is_read_only && record.status == TrackStatusKind::Ok {
                record.status = TrackStatusKind::Readonly;
                record.status_message = Some("File has read-only OS attribute".to_string());
            }
            record
        }
        Err(TagDeckError::UnsupportedFormat(msg)) => TrackRecord {
            id,
            path: path.to_string_lossy().to_string(),
            file_name,
            folder_path,
            extension,
            status: TrackStatusKind::Unsupported,
            status_message: Some(msg),
            is_duplicate_in_session: false,
            duplicate_group_id: None,
            is_read_only_file: is_read_only,
            artwork_count: 0,
            thumbnail_data_url: None,
            metadata: UnifiedMetadata::default(),
            properties: AudioProperties {
                duration_ms: 0,
                format: AudioFormat::Unknown,
                codec: "Unsupported".to_string(),
                bitrate_kbps: None,
                sample_rate_hz: None,
                bit_depth: None,
                channels: None,
                file_size_bytes,
                tag_version: None,
                id3v2_version: None,
                modified_at_ms: mod_ms,
                has_protected_dj_data: false,
                protected_summary: Vec::new(),
            },
            raw_tags: Vec::new(),
        },
        Err(err) => corrupted_record(id, path, file_name, folder_path, extension, err.to_string()),
    }
}

fn corrupted_record(
    id: String,
    path: &Path,
    file_name: String,
    folder_path: String,
    extension: String,
    message: String,
) -> TrackRecord {
    TrackRecord {
        id,
        path: path.to_string_lossy().to_string(),
        file_name,
        folder_path,
        extension,
        status: TrackStatusKind::Corrupted,
        status_message: Some(message),
        is_duplicate_in_session: false,
        duplicate_group_id: None,
        is_read_only_file: false,
        artwork_count: 0,
        thumbnail_data_url: None,
        metadata: UnifiedMetadata::default(),
        properties: AudioProperties {
            duration_ms: 0,
            format: AudioFormat::Unknown,
            codec: "Unreadable".to_string(),
            bitrate_kbps: None,
            sample_rate_hz: None,
            bit_depth: None,
            channels: None,
            file_size_bytes: 0,
            tag_version: None,
            id3v2_version: None,
            modified_at_ms: 0,
            has_protected_dj_data: false,
            protected_summary: Vec::new(),
        },
        raw_tags: Vec::new(),
    }
}

pub fn detect_file_type(path: &Path) -> AppResult<FileType> {
    let probe = Probe::open(path)
        .map_err(|e| TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: e.to_string(),
        })?
        .guess_file_type()
        .map_err(|e| TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
    probe
        .file_type()
        .ok_or_else(|| TagDeckError::UnsupportedFormat(path.display().to_string()))
}

fn read_concrete_track(
    path: &Path,
    ext: &str,
    file_size_bytes: u64,
    modified_at_ms: i64,
    is_read_only: bool,
) -> AppResult<TrackRecord> {
    let ftype = detect_file_type(path)?;
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let opts = ParseOptions::new();

    match ftype {
        FileType::Mpeg => {
            let mpeg = MpegFile::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = mpeg.properties();
            let (meta, raw, prot, tag_ver, id3_ver, pics) = if let Some(id3) = mpeg.id3v2() {
                let (m, r, p) = read_id3v2(id3);
                let v = id3_version_label(id3.original_version()).to_string();
                let pictures = extract_id3v2_pictures(id3);
                (
                    m,
                    r,
                    p,
                    Some(format!("ID3{}", v)),
                    Some(v),
                    pictures.into_iter().cloned().collect::<Vec<_>>(),
                )
            } else {
                (UnifiedMetadata::default(), Vec::new(), Vec::new(), None, None, Vec::new())
            };
            Ok(build_record(
                path,
                AudioFormat::Mp3,
                format!("MPEG {:?} {:?}", props.version(), props.layer()),
                props.duration().as_millis() as u64,
                Some(props.audio_bitrate()),
                Some(props.sample_rate()),
                None,
                Some(props.channels()),
                file_size_bytes,
                tag_ver,
                id3_ver,
                modified_at_ms,
                is_read_only,
                meta,
                raw,
                prot,
                &pics,
                None,
            ))
        }
        FileType::Flac => {
            let flac = FlacFile::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = flac.properties();
            let (meta, raw, prot) = if let Some(vc) = flac.vorbis_comments() {
                read_vorbis(vc, "Vorbis Comments")
            } else {
                (UnifiedMetadata::default(), Vec::new(), Vec::new())
            };
            let pics: Vec<Picture> = pictures_from_storage(&flac).into_iter().cloned().collect();
            Ok(build_record(
                path,
                AudioFormat::Flac,
                "FLAC".to_string(),
                props.duration().as_millis() as u64,
                Some(props.audio_bitrate()),
                Some(props.sample_rate()),
                Some(props.bit_depth()),
                Some(props.channels()),
                file_size_bytes,
                Some("Vorbis Comments".to_string()),
                None,
                modified_at_ms,
                is_read_only,
                meta,
                raw,
                prot,
                &pics,
                None,
            ))
        }
        FileType::Wav => {
            let wav = WavFile::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = wav.properties();
            let (mut meta, mut raw, prot, id3_ver, pics) = if let Some(id3) = wav.id3v2() {
                let (m, r, p) = read_id3v2(id3);
                let v = id3_version_label(id3.original_version()).to_string();
                let pictures: Vec<Picture> = extract_id3v2_pictures(id3).into_iter().cloned().collect();
                (m, r, p, Some(v), pictures)
            } else {
                (UnifiedMetadata::default(), Vec::new(), Vec::new(), None, Vec::new())
            };
            if let Some(riff) = wav.riff_info() {
                read_riff_info_fallback(riff, &mut meta, &mut raw);
            }
            let tag_ver = match (&id3_ver, wav.riff_info().is_some()) {
                (Some(v), true) => Some(format!("ID3{} + RIFF INFO", v)),
                (Some(v), false) => Some(format!("ID3{}", v)),
                (None, true) => Some("RIFF INFO".to_string()),
                (None, false) => None,
            };
            Ok(build_record(
                path,
                AudioFormat::Wav,
                format!("PCM / {:?}", props.format()),
                props.duration().as_millis() as u64,
                Some(props.bitrate()),
                Some(props.sample_rate()),
                Some(props.bit_depth()),
                Some(props.channels()),
                file_size_bytes,
                tag_ver,
                id3_ver,
                modified_at_ms,
                is_read_only,
                meta,
                raw,
                prot,
                &pics,
                None,
            ))
        }
        FileType::Aiff => {
            let aiff = AiffFile::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = aiff.properties();
            let (mut meta, mut raw, prot, id3_ver, pics) = if let Some(id3) = aiff.id3v2() {
                let (m, r, p) = read_id3v2(id3);
                let v = id3_version_label(id3.original_version()).to_string();
                let pictures: Vec<Picture> = extract_id3v2_pictures(id3).into_iter().cloned().collect();
                (m, r, p, Some(v), pictures)
            } else {
                (UnifiedMetadata::default(), Vec::new(), Vec::new(), None, Vec::new())
            };
            if let Some(text_chunks) = aiff.text_chunks() {
                read_aiff_text_fallback(text_chunks, &mut meta, &mut raw);
            }
            Ok(build_record(
                path,
                AudioFormat::Aiff,
                "AIFF PCM".to_string(),
                props.duration().as_millis() as u64,
                Some(props.audio_bitrate()),
                Some(props.sample_rate()),
                Some(props.sample_size().min(255) as u8),
                Some(props.channels().min(255) as u8),
                file_size_bytes,
                id3_ver.as_ref().map(|v| format!("ID3{}", v)),
                id3_ver,
                modified_at_ms,
                is_read_only,
                meta,
                raw,
                prot,
                &pics,
                None,
            ))
        }
        FileType::Mp4 => {
            let mp4 = Mp4File::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = mp4.properties();
            let is_alac = *props.codec() == Mp4Codec::ALAC;
            let fmt = if is_alac {
                AudioFormat::Alac
            } else {
                AudioFormat::M4a
            };
            let codec = match props.codec() {
                Mp4Codec::ALAC => "ALAC (Apple Lossless)",
                Mp4Codec::AAC => "AAC-LC (MP4)",
                Mp4Codec::MP3 => "MP3 (MP4)",
                Mp4Codec::FLAC => "FLAC (MP4)",
                _ => "MP4 Audio",
            };
            let (meta, raw, prot, pics) = if let Some(ilst) = mp4.ilst() {
                let (m, r, p) = read_mp4(ilst);
                let pictures: Vec<Picture> = extract_mp4_pictures(ilst).into_iter().cloned().collect();
                (m, r, p, pictures)
            } else {
                (UnifiedMetadata::default(), Vec::new(), Vec::new(), Vec::new())
            };
            Ok(build_record(
                path,
                fmt,
                codec.to_string(),
                props.duration().as_millis() as u64,
                Some(props.audio_bitrate()),
                Some(props.sample_rate()),
                None,
                Some(props.channels()),
                file_size_bytes,
                Some("MP4 ilst".to_string()),
                None,
                modified_at_ms,
                is_read_only,
                meta,
                raw,
                prot,
                &pics,
                None,
            ))
        }
        FileType::Vorbis => {
            let ogg = VorbisFile::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = ogg.properties();
            let vc = ogg.vorbis_comments();
            let (meta, raw, prot) = read_vorbis(vc, "Ogg Vorbis Comments");
            let pics: Vec<Picture> = pictures_from_storage(vc).into_iter().cloned().collect();
            Ok(build_record(
                path,
                AudioFormat::Ogg,
                "Ogg Vorbis".to_string(),
                props.duration().as_millis() as u64,
                Some(props.audio_bitrate()),
                Some(props.sample_rate()),
                None,
                Some(props.channels()),
                file_size_bytes,
                Some("Vorbis Comments".to_string()),
                None,
                modified_at_ms,
                is_read_only,
                meta,
                raw,
                prot,
                &pics,
                None,
            ))
        }
        FileType::Opus => {
            let opus = OpusFile::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = opus.properties();
            let vc = opus.vorbis_comments();
            let (meta, raw, prot) = read_vorbis(vc, "Opus Vorbis Comments");
            let pics: Vec<Picture> = pictures_from_storage(vc).into_iter().cloned().collect();
            Ok(build_record(
                path,
                AudioFormat::Opus,
                "Opus".to_string(),
                props.duration().as_millis() as u64,
                Some(props.audio_bitrate()),
                Some(48_000),
                None,
                Some(props.channels()),
                file_size_bytes,
                Some("Vorbis Comments".to_string()),
                None,
                modified_at_ms,
                is_read_only,
                meta,
                raw,
                prot,
                &pics,
                None,
            ))
        }
        FileType::Aac => {
            let aac = AacFile::read_from(&mut reader, opts).map_err(|e| {
                TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                }
            })?;
            let props = aac.properties();
            let (meta, raw, prot) = read_adts_aac(&aac);
            let mut rec = build_record(
                path,
                AudioFormat::Aac,
                "AAC (ADTS Raw Stream)".to_string(),
                props.duration().as_millis() as u64,
                Some(props.audio_bitrate()),
                Some(props.sample_rate()),
                None,
                Some(props.channels()),
                file_size_bytes,
                aac.id3v2()
                    .map(|t| format!("ID3{}", id3_version_label(t.original_version()))),
                aac.id3v2()
                    .map(|t| id3_version_label(t.original_version()).to_string()),
                modified_at_ms,
                true,
                meta,
                raw,
                prot,
                &[],
                Some("Raw ADTS .aac is read-only; remux to .m4a for full tag editing".to_string()),
            );
            rec.status = TrackStatusKind::Readonly;
            Ok(rec)
        }
        _ => Err(TagDeckError::UnsupportedFormat(format!(
            "Unsupported format (.{})",
            ext
        ))),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_record(
    path: &Path,
    format: AudioFormat,
    codec: String,
    duration_ms: u64,
    bitrate_kbps: Option<u32>,
    sample_rate_hz: Option<u32>,
    bit_depth: Option<u8>,
    channels: Option<u8>,
    file_size_bytes: u64,
    tag_version: Option<String>,
    id3v2_version: Option<String>,
    modified_at_ms: i64,
    is_read_only_file: bool,
    metadata: UnifiedMetadata,
    raw_tags: Vec<crate::models::tags::RawTagEntry>,
    protected_summary: Vec<String>,
    pictures: &[Picture],
    status_message: Option<String>,
) -> TrackRecord {
    let thumb = pictures
        .first()
        .and_then(|pic| create_thumbnail_data_url(pic.data()));

    TrackRecord {
        id: String::new(),
        path: path.to_string_lossy().to_string(),
        file_name: String::new(),
        folder_path: String::new(),
        extension: String::new(),
        status: TrackStatusKind::Ok,
        status_message,
        is_duplicate_in_session: false,
        duplicate_group_id: None,
        is_read_only_file,
        artwork_count: pictures.len(),
        thumbnail_data_url: thumb,
        metadata,
        properties: AudioProperties {
            duration_ms,
            format,
            codec,
            bitrate_kbps,
            sample_rate_hz,
            bit_depth,
            channels,
            file_size_bytes,
            tag_version,
            id3v2_version,
            modified_at_ms,
            has_protected_dj_data: !protected_summary.is_empty(),
            protected_summary,
        },
        raw_tags,
    }
}

pub fn extract_artworks_from_path(path: &Path) -> AppResult<Vec<ArtworkItem>> {
    let ftype = detect_file_type(path)?;
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let opts = ParseOptions::new();

    let pictures: Vec<Picture> = match ftype {
        FileType::Mpeg => {
            let f = MpegFile::read_from(&mut reader, opts)
                .map_err(|e| TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
            f.id3v2()
                .map(|t| extract_id3v2_pictures(t).into_iter().cloned().collect())
                .unwrap_or_default()
        }
        FileType::Flac => {
            let f = FlacFile::read_from(&mut reader, opts)
                .map_err(|e| TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
            pictures_from_storage(&f).into_iter().cloned().collect()
        }
        FileType::Wav => {
            let f = WavFile::read_from(&mut reader, opts)
                .map_err(|e| TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
            f.id3v2()
                .map(|t| extract_id3v2_pictures(t).into_iter().cloned().collect())
                .unwrap_or_default()
        }
        FileType::Aiff => {
            let f = AiffFile::read_from(&mut reader, opts)
                .map_err(|e| TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
            f.id3v2()
                .map(|t| extract_id3v2_pictures(t).into_iter().cloned().collect())
                .unwrap_or_default()
        }
        FileType::Mp4 => {
            let f = Mp4File::read_from(&mut reader, opts)
                .map_err(|e| TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
            f.ilst()
                .map(|t| extract_mp4_pictures(t).into_iter().cloned().collect())
                .unwrap_or_default()
        }
        FileType::Vorbis => {
            let f = VorbisFile::read_from(&mut reader, opts)
                .map_err(|e| TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
            pictures_from_storage(f.vorbis_comments())
                .into_iter()
                .cloned()
                .collect()
        }
        FileType::Opus => {
            let f = OpusFile::read_from(&mut reader, opts)
                .map_err(|e| TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
            pictures_from_storage(f.vorbis_comments())
                .into_iter()
                .cloned()
                .collect()
        }
        _ => Vec::new(),
    };

    Ok(pictures
        .into_iter()
        .enumerate()
        .map(|(index, pic)| {
            let (width, height) = image_dimensions(pic.data());
            ArtworkItem {
                index,
                picture_type: PictureTypeName::from(pic.pic_type()),
                mime_type: mime_to_str(pic.mime_type()),
                width,
                height,
                byte_size: pic.data().len(),
                description: pic.description().map(|d| d.to_string()),
                data_base64: base64::engine::general_purpose::STANDARD.encode(pic.data()),
            }
        })
        .collect())
}
