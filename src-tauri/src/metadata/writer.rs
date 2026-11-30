use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, FileType};
use lofty::flac::FlacFile;
use lofty::id3::v2::{Id3v2Tag, Id3v2Version};
use lofty::iff::aiff::AiffFile;
use lofty::iff::wav::{RiffInfoList, WavFile};
use lofty::mp4::{Ilst, Mp4File};
use lofty::mpeg::MpegFile;
use lofty::ogg::{OpusFile, VorbisComments, VorbisFile};

use crate::errors::{AppResult, TagDeckError};
use crate::filesystem::atomic::{atomic_replace, copy_to_temp_sibling};
use crate::metadata::adapters::{
    compute_protected_fingerprint,
    id3v2_adapter::apply_id3v2_patch,
    mp4_adapter::apply_mp4_patch,
    riff_aiff_adapter::sync_riff_info_from_patch,
    vorbis_adapter::{apply_ogg_picture_storage, apply_vorbis_patch},
};
use crate::metadata::reader::{detect_file_type, read_track_record};
use crate::metadata::validation::validate_pre_write;
use crate::models::settings::{AppSettings, Id3VersionPolicy};
use crate::models::tags::{PatchValue, SaveTrackRequest};
use crate::models::track::{TrackRecord, TrackStatusKind};

/// Guarantees a trailing FLAC PADDING block exists before invoking Lofty's FLAC writer,
/// working around `lofty 0.22.4`'s file-offset splice bug when no trailing PADDING block is present.
fn ensure_flac_terminal_padding(file: &mut std::fs::File) -> AppResult<()> {
    file.seek(SeekFrom::Start(0))?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    if &magic != b"fLaC" {
        file.seek(SeekFrom::Start(0))?;
        return Ok(());
    }

    loop {
        let hdr_offset = file.stream_position()?;
        let mut hdr = [0u8; 4];
        if file.read_exact(&mut hdr).is_err() {
            file.seek(SeekFrom::Start(0))?;
            return Ok(());
        }
        let is_last = (hdr[0] & 0x80) != 0;
        let block_type = hdr[0] & 0x7F;
        let block_len = u32::from_be_bytes([0, hdr[1], hdr[2], hdr[3]]) as u64;
        file.seek(SeekFrom::Current(block_len as i64))?;

        if is_last {
            if block_type == 1 {
                file.seek(SeekFrom::Start(0))?;
                return Ok(());
            }
            let block_end = file.stream_position()?;
            let mut tail = Vec::new();
            file.read_to_end(&mut tail)?;

            file.seek(SeekFrom::Start(hdr_offset))?;
            file.write_all(&[hdr[0] & 0x7F])?;

            file.seek(SeekFrom::Start(block_end))?;
            file.set_len(block_end)?;
            file.write_all(&[0x81, 0x00, 0x00, 0x00])?;
            file.write_all(&tail)?;
            file.seek(SeekFrom::Start(0))?;
            return Ok(());
        }
    }
}

fn resolve_id3_v23_flag(existing_ver: Id3v2Version, policy: Id3VersionPolicy) -> bool {
    match policy {
        Id3VersionPolicy::Preserve => existing_ver == Id3v2Version::V3,
        Id3VersionPolicy::V23 => true,
        Id3VersionPolicy::V24 => false,
    }
}

pub fn write_track_atomically(
    req: &SaveTrackRequest,
    settings: &AppSettings,
    force_id3_version: Option<Id3VersionPolicy>,
) -> AppResult<(TrackRecord, Vec<String>)> {
    let target_path = Path::new(&req.path);
    validate_pre_write(req)?;

    let before_record = read_track_record(target_path, Some(req.track_id.clone()));
    if before_record.status == TrackStatusKind::Corrupted {
        return Err(TagDeckError::CorruptedFile {
            path: req.path.clone(),
            message: before_record
                .status_message
                .unwrap_or_else(|| "Unreadable file".to_string()),
        });
    }
    if before_record.properties.format == crate::models::tags::AudioFormat::Aac {
        return Err(TagDeckError::UnsupportedFormat(
            "Raw ADTS .aac files are read-only in TagDeck to protect audio stream compatibility".to_string(),
        ));
    }

    let before_protected = compute_protected_fingerprint(&before_record.raw_tags);
    let ftype = detect_file_type(target_path)?;
    let mut warnings = Vec::new();

    // Copy to sibling temp file on the SAME volume so atomic rename cannot fail across drives
    let tmp_guard = copy_to_temp_sibling(target_path)?;
    let policy = force_id3_version.unwrap_or(settings.id3_version_policy);

    {
        let mut tmp_file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&tmp_guard.path)?;

        match ftype {
            FileType::Mpeg => {
                let mut mpeg = MpegFile::read_from(&mut tmp_file, ParseOptions::new())
                    .map_err(|e| TagDeckError::CorruptedFile {
                        path: req.path.clone(),
                        message: e.to_string(),
                    })?;
                if mpeg.id3v2().is_none() {
                    mpeg.set_id3v2(Id3v2Tag::new());
                }
                let tag = mpeg.id3v2_mut().unwrap();
                let use_v23 = resolve_id3_v23_flag(tag.original_version(), policy);
                apply_id3v2_patch(
                    tag,
                    &before_record.metadata,
                    &req.fields,
                    &req.raw_mutations,
                    &req.artwork_op,
                    settings.key_storage_notation,
                )?;
                tmp_file.seek(SeekFrom::Start(0))?;
                let mut write_opts = WriteOptions::default();
                let write_opts = write_opts.use_id3v23(use_v23);
                mpeg.save_to(&mut tmp_file, write_opts)
                    .map_err(|e| TagDeckError::Io(e.to_string()))?;
            }
            FileType::Flac => {
                let mut flac = FlacFile::read_from(&mut tmp_file, ParseOptions::new())
                    .map_err(|e| TagDeckError::CorruptedFile {
                        path: req.path.clone(),
                        message: e.to_string(),
                    })?;
                if flac.vorbis_comments().is_none() {
                    flac.set_vorbis_comments(VorbisComments::default());
                }
                {
                    let vc = flac.vorbis_comments_mut().unwrap();
                    apply_vorbis_patch(
                        vc,
                        &req.fields,
                        &req.raw_mutations,
                        settings.key_storage_notation,
                    )?;
                }
                apply_ogg_picture_storage(&mut flac, &req.artwork_op)?;
                ensure_flac_terminal_padding(&mut tmp_file)?;
                flac.save_to(&mut tmp_file, WriteOptions::default().preferred_padding(0))
                    .map_err(|e| TagDeckError::Io(e.to_string()))?;
            }
            FileType::Wav => {
                let mut wav = WavFile::read_from(&mut tmp_file, ParseOptions::new())
                    .map_err(|e| TagDeckError::CorruptedFile {
                        path: req.path.clone(),
                        message: e.to_string(),
                    })?;
                if wav.id3v2().is_none() {
                    wav.set_id3v2(Id3v2Tag::new());
                }
                let use_v23 = {
                    let tag = wav.id3v2_mut().unwrap();
                    let flag = resolve_id3_v23_flag(tag.original_version(), policy);
                    apply_id3v2_patch(
                        tag,
                        &before_record.metadata,
                        &req.fields,
                        &req.raw_mutations,
                        &req.artwork_op,
                        settings.key_storage_notation,
                    )?;
                    flag
                };
                if wav.riff_info().is_none() {
                    wav.set_riff_info(RiffInfoList::new());
                }
                if let Some(riff) = wav.riff_info_mut() {
                    sync_riff_info_from_patch(riff, &req.fields);
                }
                tmp_file.seek(SeekFrom::Start(0))?;
                let mut write_opts = WriteOptions::default();
                let write_opts = write_opts.use_id3v23(use_v23);
                wav.save_to(&mut tmp_file, write_opts)
                    .map_err(|e| TagDeckError::Io(e.to_string()))?;
            }
            FileType::Aiff => {
                let mut aiff = AiffFile::read_from(&mut tmp_file, ParseOptions::new())
                    .map_err(|e| TagDeckError::CorruptedFile {
                        path: req.path.clone(),
                        message: e.to_string(),
                    })?;
                if aiff.id3v2().is_none() {
                    aiff.set_id3v2(Id3v2Tag::new());
                }
                let tag = aiff.id3v2_mut().unwrap();
                let use_v23 = resolve_id3_v23_flag(tag.original_version(), policy);
                apply_id3v2_patch(
                    tag,
                    &before_record.metadata,
                    &req.fields,
                    &req.raw_mutations,
                    &req.artwork_op,
                    settings.key_storage_notation,
                )?;
                tmp_file.seek(SeekFrom::Start(0))?;
                let mut write_opts = WriteOptions::default();
                let write_opts = write_opts.use_id3v23(use_v23);
                aiff.save_to(&mut tmp_file, write_opts)
                    .map_err(|e| TagDeckError::Io(e.to_string()))?;
            }
            FileType::Mp4 => {
                let mut mp4 = Mp4File::read_from(&mut tmp_file, ParseOptions::new())
                    .map_err(|e| TagDeckError::CorruptedFile {
                        path: req.path.clone(),
                        message: e.to_string(),
                    })?;
                if mp4.ilst().is_none() {
                    mp4.set_ilst(Ilst::new());
                }
                let ilst = mp4.ilst_mut().unwrap();
                apply_mp4_patch(
                    ilst,
                    &before_record.metadata,
                    &req.fields,
                    &req.raw_mutations,
                    &req.artwork_op,
                    settings.key_storage_notation,
                    &mut warnings,
                )?;
                tmp_file.seek(SeekFrom::Start(0))?;
                mp4.save_to(&mut tmp_file, WriteOptions::default())
                    .map_err(|e| TagDeckError::Io(e.to_string()))?;
            }
            FileType::Vorbis => {
                let mut ogg = VorbisFile::read_from(&mut tmp_file, ParseOptions::new())
                    .map_err(|e| TagDeckError::CorruptedFile {
                        path: req.path.clone(),
                        message: e.to_string(),
                    })?;
                let vc = ogg.vorbis_comments_mut();
                apply_vorbis_patch(
                    vc,
                    &req.fields,
                    &req.raw_mutations,
                    settings.key_storage_notation,
                )?;
                apply_ogg_picture_storage(vc, &req.artwork_op)?;
                tmp_file.seek(SeekFrom::Start(0))?;
                ogg.save_to(&mut tmp_file, WriteOptions::default())
                    .map_err(|e| TagDeckError::Io(e.to_string()))?;
            }
            FileType::Opus => {
                let mut opus = OpusFile::read_from(&mut tmp_file, ParseOptions::new())
                    .map_err(|e| TagDeckError::CorruptedFile {
                        path: req.path.clone(),
                        message: e.to_string(),
                    })?;
                let vc = opus.vorbis_comments_mut();
                apply_vorbis_patch(
                    vc,
                    &req.fields,
                    &req.raw_mutations,
                    settings.key_storage_notation,
                )?;
                apply_ogg_picture_storage(vc, &req.artwork_op)?;
                tmp_file.seek(SeekFrom::Start(0))?;
                opus.save_to(&mut tmp_file, WriteOptions::default())
                    .map_err(|e| TagDeckError::Io(e.to_string()))?;
            }
            _ => {
                return Err(TagDeckError::UnsupportedFormat(req.path.clone()));
            }
        }
        tmp_file.sync_all()?;
    }

    // Post-write verification on the temp file BEFORE replacing the original!
    let verified_tmp = read_track_record(&tmp_guard.path, Some(req.track_id.clone()));
    if verified_tmp.status == TrackStatusKind::Corrupted {
        return Err(TagDeckError::VerificationFailed {
            path: req.path.clone(),
            message: verified_tmp
                .status_message
                .unwrap_or_else(|| "Written temp file failed readability verification".to_string()),
        });
    }

    verify_written_fields(req, &before_protected, &verified_tmp)?;

    // Atomic replacement (original remains untouched if anything above failed!)
    atomic_replace(tmp_guard, target_path)?;

    let final_record = read_track_record(target_path, Some(req.track_id.clone()));
    Ok((final_record, warnings))
}

fn verify_written_fields(
    req: &SaveTrackRequest,
    before_protected: &[(String, usize, String)],
    verified: &TrackRecord,
) -> AppResult<()> {
    // 1. Ensure protected DJ/binary frames were not dropped or altered unless explicitly allowed
    let explicit_prot_delete = req.raw_mutations.iter().any(|m| m.allow_protected);
    if !explicit_prot_delete {
        let after_protected = compute_protected_fingerprint(&verified.raw_tags);
        if before_protected != after_protected {
            return Err(TagDeckError::VerificationFailed {
                path: req.path.clone(),
                message: "Protected DJ or binary metadata fingerprint changed unexpectedly".to_string(),
            });
        }
    }

    // 2. Verify core text fields written match requested changes
    if let Some(PatchValue::Set { .. }) = req.fields.get("title") {
        let expected = req.fields.get("title").and_then(|p| p.as_str()).map(|s| s.trim());
        if expected.is_some_and(|e| !e.is_empty())
            && verified.metadata.title.as_deref() != expected
        {
            return Err(TagDeckError::VerificationFailed {
                path: req.path.clone(),
                message: "Title mismatch during post-write verification".to_string(),
            });
        }
    }

    if let Some(PatchValue::Set { .. }) = req.fields.get("artist") {
        let expected = req.fields.get("artist").and_then(|p| p.as_str()).map(|s| s.trim());
        if expected.is_some_and(|e| !e.is_empty())
            && verified.metadata.artist.as_deref() != expected
        {
            return Err(TagDeckError::VerificationFailed {
                path: req.path.clone(),
                message: "Artist mismatch during post-write verification".to_string(),
            });
        }
    }

    Ok(())
}
