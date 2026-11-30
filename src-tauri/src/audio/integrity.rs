use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::errors::{AppResult, TagDeckError};

/// Computes a deterministic SHA-256 hash of the encoded audio payload packets ONLY,
/// ignoring all metadata containers (ID3v2, ID3v1, VorbisComments, FLAC PICTURE, MP4 ilst, RIFF INFO).
/// This guarantees verifying bit-exact audio preservation before and after tag edits.
pub fn compute_audio_stream_sha256(path: &Path) -> AppResult<String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // For WAV and AIFF, hash the exact raw `data` / `SSND` chunk bytes directly so even
    // chunk-level PCM byte integrity is proven bit-for-bit.
    if ext == "wav" {
        return hash_iff_chunk(path, b"data", false);
    }
    if ext == "aiff" || ext == "aif" {
        return hash_iff_chunk(path, b"SSND", true);
    }

    // For Opus in Ogg, Symphonia 0.5 does not decode Opus packets, so extract non-header Ogg audio packets
    if ext == "opus" {
        return hash_ogg_opus_audio_packets(path);
    }

    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if !ext.is_empty() {
        hint.with_extension(&ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: format!("Symphonia probe failed: {}", e),
        })?;

    let mut format = probed.format;
    let track_id = format
        .default_track()
        .ok_or_else(|| TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "No audio track found".to_string(),
        })?
        .id;

    let mut hasher = Sha256::new();
    let mut packet_count = 0usize;

    loop {
        match format.next_packet() {
            Ok(packet) => {
                if packet.track_id() == track_id {
                    hasher.update(packet.buf());
                    packet_count += 1;
                }
            }
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                continue;
            }
            Err(err) => {
                return Err(TagDeckError::CorruptedFile {
                    path: path.display().to_string(),
                    message: format!("Symphonia packet read error: {}", err),
                });
            }
        }
    }

    if packet_count == 0 {
        return Err(TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "Stream contained zero audio packets".to_string(),
        });
    }

    Ok(hex::encode(hasher.finalize()))
}

fn hash_iff_chunk(path: &Path, target_id: &[u8; 4], big_endian: bool) -> AppResult<String> {
    let bytes = std::fs::read(path)?;
    if bytes.len() < 12 {
        return Err(TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "IFF file truncated".to_string(),
        });
    }
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let size_bytes = [bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]];
        let size = if big_endian {
            u32::from_be_bytes(size_bytes) as usize
        } else {
            u32::from_le_bytes(size_bytes) as usize
        };
        let payload_start = pos + 8;
        let payload_end = (payload_start + size).min(bytes.len());
        if chunk_id == target_id {
            let mut hasher = Sha256::new();
            hasher.update(&bytes[payload_start..payload_end]);
            return Ok(hex::encode(hasher.finalize()));
        }
        let padded = size + (size % 2);
        pos = payload_start + padded;
    }

    Err(TagDeckError::CorruptedFile {
        path: path.display().to_string(),
        message: format!("Chunk {:?} not found", std::str::from_utf8(target_id)),
    })
}

fn hash_ogg_opus_audio_packets(path: &Path) -> AppResult<String> {
    let mut data = Vec::new();
    File::open(path)?.read_to_end(&mut data)?;
    let mut hasher = Sha256::new();
    let mut pos = 0usize;
    let mut audio_pages = 0usize;

    while pos + 27 <= data.len() {
        if &data[pos..pos + 4] != b"OggS" {
            return Err(TagDeckError::CorruptedFile {
                path: path.display().to_string(),
                message: "Invalid OggS page sync".to_string(),
            });
        }
        let n_segments = data[pos + 26] as usize;
        if pos + 27 + n_segments > data.len() {
            break;
        }
        let seg_table = &data[pos + 27..pos + 27 + n_segments];
        let body_len: usize = seg_table.iter().map(|&b| b as usize).sum();
        let body_start = pos + 27 + n_segments;
        let body_end = (body_start + body_len).min(data.len());
        let body = &data[body_start..body_end];

        // Exclude OpusHead and OpusTags metadata packets; hash every audio packet payload
        if !body.starts_with(b"OpusHead") && !body.starts_with(b"OpusTags") {
            hasher.update(body);
            audio_pages += 1;
        }
        pos = body_end;
    }

    if audio_pages == 0 {
        return Err(TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "No Opus audio pages found".to_string(),
        });
    }

    Ok(hex::encode(hasher.finalize()))
}
