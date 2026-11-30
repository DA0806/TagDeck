use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Cursor, Seek, SeekFrom};
use std::path::Path;

use base64::Engine;
use image::{ImageFormat, RgbImage};
use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::AudioFile;
use lofty::id3::v2::{
    CommentFrame, Frame, FrameId, GeneralEncapsulatedObject, Id3v2Tag,
    PopularimeterFrame, PrivateFrame, UniqueFileIdentifierFrame,
};
use lofty::mp4::{Atom, AtomData, AtomIdent, Ilst};
use lofty::mpeg::MpegFile;
use lofty::TextEncoding;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use tagdeck_lib::audio::integrity::compute_audio_stream_sha256;
use tagdeck_lib::errors::TagDeckError;
use tagdeck_lib::filesystem::backups::BackupManager;
use tagdeck_lib::metadata::adapters::mp4_adapter::{apply_mp4_patch, read_mp4};
use tagdeck_lib::metadata::artwork::{transform_artwork, ArtworkTransformRequest};
use tagdeck_lib::metadata::key_notation::{format_key, lookup_key, KEY_TABLE};
use tagdeck_lib::metadata::reader::{extract_artworks_from_path, read_track_record};
use tagdeck_lib::metadata::validation::modified_ms;
use tagdeck_lib::metadata::writer::write_track_atomically;
use tagdeck_lib::models::settings::{AppSettings, KeyNotation};
use tagdeck_lib::models::tags::{
    ArtworkInputItem, ArtworkUpdateOp, PatchValue, PictureTypeName, SaveTrackRequest,
};
use tagdeck_lib::models::track::TrackStatusKind;

fn file_sha256(path: &Path) -> String {
    let bytes = std::fs::read(path).expect("read file for sha256");
    hex::encode(Sha256::digest(&bytes))
}

fn create_test_mp3(path: &Path) {
    // 6 valid MPEG-1 Layer III 128kbps 44100Hz Stereo frames (417 bytes each)
    let mut data = Vec::new();
    for i in 0..6u8 {
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB; // MPEG1 Layer3 no CRC
        frame[2] = 0x90; // 128kbps, 44100Hz, no padding
        frame[3] = 0x00; // Stereo
        // Put deterministic non-zero payload bytes
        frame[36] = b'T';
        frame[37] = b'D';
        frame[38] = i;
        data.extend_from_slice(&frame);
    }
    std::fs::write(path, data).expect("write test mp3");
}

fn create_test_wav(path: &Path) {
    let sample_rate: u32 = 44100;
    let channels: u16 = 2;
    let bits: u16 = 16;
    let num_samples: usize = 4410; // 0.1s
    let data_size = (num_samples * channels as usize * (bits as usize / 8)) as u32;

    let mut out = Vec::with_capacity(44 + data_size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_size).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    for i in 0..(num_samples * channels as usize) {
        let sample = ((i % 64) as i16 - 32) * 100;
        out.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, out).expect("write test wav");
}

fn create_test_aiff(path: &Path) {
    let num_frames: u32 = 4410;
    let ssnd_data_size = num_frames * 2 * 2;
    let ssnd_chunk_size = 8 + ssnd_data_size;
    let form_size = 4 + (8 + 18) + (8 + ssnd_chunk_size);

    let mut out = Vec::new();
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&form_size.to_be_bytes());
    out.extend_from_slice(b"AIFF");
    out.extend_from_slice(b"COMM");
    out.extend_from_slice(&18u32.to_be_bytes());
    out.extend_from_slice(&2u16.to_be_bytes()); // channels
    out.extend_from_slice(&num_frames.to_be_bytes());
    out.extend_from_slice(&16u16.to_be_bytes()); // sample size
    // 80-bit extended float for 44100.0 Hz: 0x400E 0xAC44 0000 0000 0000
    out.extend_from_slice(&[0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    out.extend_from_slice(b"SSND");
    out.extend_from_slice(&ssnd_chunk_size.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes()); // offset
    out.extend_from_slice(&0u32.to_be_bytes()); // blockSize
    for i in 0..(num_frames * 2) {
        let s = ((i % 32) as i16 - 16) * 200;
        out.extend_from_slice(&s.to_be_bytes());
    }
    std::fs::write(path, out).expect("write test aiff");
}

fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            if crc & 0x80 != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn create_test_flac(path: &Path) {
    // Valid fLaC file with STREAMINFO (block size=16, 16 samples, 44100Hz, 1ch, 16-bit) + 1 CONSTANT subframe
    let mut out = Vec::new();
    out.extend_from_slice(b"fLaC");
    // Metadata block header: last=1 (0x80), type=0 (STREAMINFO), length=34
    out.push(0x80);
    out.extend_from_slice(&[0x00, 0x00, 0x22]);
    let mut si = [0u8; 34];
    si[0..2].copy_from_slice(&16u16.to_be_bytes()); // min block size
    si[2..4].copy_from_slice(&16u16.to_be_bytes()); // max block size
    // 44100Hz (20 bits) | 0 (channels-1 = 0 -> 1ch) | 15 (bps-1 = 15 -> 16-bit) | 16 total samples
    // Byte 10..13: sample_rate(20) + ch(3) + bps(5) + total_samples_hi(4)
    // 44100 = 0x0AC44
    si[10] = 0x0A;
    si[11] = 0xC4;
    si[12] = 0x40; // sr low4=4, ch=000, bps_hi1=0
    si[13] = 0xF0; // bps_lo4=1111, total_hi4=0
    si[17] = 16;   // total samples = 16
    out.extend_from_slice(&si);

    // 1 valid FLAC audio frame: sync 0xFFF8, blocksize=16 (code 0x6 -> 0110 -> wait, 0xF for 16? No: 0001 = 192; 0110 = 8-bit (n-1) at end of header!)
    // Use block_size_code = 6 (8-bit size - 1), sample_rate_code = 9 (44100Hz), channel=0 (mono), bps=4 (16-bit)
    let mut frame = vec![
        0xFF,
        0xF8,
        0x69, // block=6 (8-bit n-1), sr=9 (44100Hz)
        0x08, // ch=0 (mono), bps=4 (16bit -> 0b100 << 1 = 0x08), reserved=0
        0x00, // UTF-8 frame number 0
        15,   // block size - 1 = 15 -> 16 samples
    ];
    let hdr_crc = flac_crc8(&frame);
    frame.push(hdr_crc);
    // Subframe header: CONSTANT (type 000000), wasted=0 -> 0x00
    frame.push(0x00);
    // 16-bit constant sample value (0x0102)
    frame.extend_from_slice(&[0x01, 0x02]);
    let frame_crc = flac_crc16(&frame);
    frame.extend_from_slice(&frame_crc.to_be_bytes());
    out.extend_from_slice(&frame);

    std::fs::write(path, out).expect("write test flac");
}

fn ogg_crc(page: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &b in page {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            if crc & 0x8000_0000 != 0 {
                crc = (crc << 1) ^ 0x04C1_1DB7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn build_ogg_page(header_type: u8, granule: u64, serial: u32, seq: u32, payload: &[u8]) -> Vec<u8> {
    let mut page = Vec::new();
    page.extend_from_slice(b"OggS");
    page.push(0); // version
    page.push(header_type);
    page.extend_from_slice(&granule.to_le_bytes());
    page.extend_from_slice(&serial.to_le_bytes());
    page.extend_from_slice(&seq.to_le_bytes());
    page.extend_from_slice(&[0u8; 4]); // CRC placeholder
    let num_segs = ((payload.len() / 255) + 1) as u8;
    page.push(num_segs);
    let mut rem = payload.len();
    for _ in 0..num_segs {
        let seg = rem.min(255) as u8;
        page.push(seg);
        rem -= seg as usize;
    }
    page.extend_from_slice(payload);
    let crc = ogg_crc(&page);
    page[22..26].copy_from_slice(&crc.to_le_bytes());
    page
}

fn create_test_opus(path: &Path) {
    let serial = 0x1122_3344;
    let mut opus_head = Vec::new();
    opus_head.extend_from_slice(b"OpusHead");
    opus_head.push(1); // version
    opus_head.push(2); // channels
    opus_head.extend_from_slice(&312u16.to_le_bytes()); // pre-skip
    opus_head.extend_from_slice(&48000u32.to_le_bytes()); // input sample rate
    opus_head.extend_from_slice(&0i16.to_le_bytes()); // output gain
    opus_head.push(0); // mapping family

    let mut opus_tags = Vec::new();
    opus_tags.extend_from_slice(b"OpusTags");
    let vendor = b"TagDeckTest";
    opus_tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    opus_tags.extend_from_slice(vendor);
    opus_tags.extend_from_slice(&0u32.to_le_bytes()); // 0 comments

    // Valid Opus DTX/silence packet (3 bytes)
    let audio_pkt = [0xF8u8, 0xFF, 0xFE];

    let mut out = Vec::new();
    out.extend_from_slice(&build_ogg_page(0x02, 0, serial, 0, &opus_head));
    out.extend_from_slice(&build_ogg_page(0x00, 0, serial, 1, &opus_tags));
    out.extend_from_slice(&build_ogg_page(0x04, 960, serial, 2, &audio_pkt));
    std::fs::write(path, out).expect("write test opus");
}

fn create_sample_png_base64(width: u32, height: u32) -> String {
    let mut img = RgbImage::new(width, height);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = image::Rgb([(x % 255) as u8, (y % 255) as u8, 220]);
    }
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).unwrap();
    base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
}

fn make_patch_req(path: &Path, fields: HashMap<String, PatchValue>) -> SaveTrackRequest {
    SaveTrackRequest {
        track_id: "test-id".to_string(),
        path: path.to_string_lossy().to_string(),
        expected_modified_ms: modified_ms(path).unwrap_or(0),
        fields,
        raw_mutations: Vec::new(),
        artwork_op: ArtworkUpdateOp::default(),
    }
}

#[test]
fn test_1_to_5_roundtrip_tagless_dj_preservation_and_audio_stream_sha256() {
    let dir = TempDir::new().unwrap();
    let settings = AppSettings::default();

    // Test tagless MP3, FLAC, WAV, AIFF, Opus round-trips & bit-exact audio stream preservation
    let mp3 = dir.path().join("track.mp3");
    let flac = dir.path().join("track.flac");
    let wav = dir.path().join("track.wav");
    let aiff = dir.path().join("track.aiff");
    let opus = dir.path().join("track.opus");

    create_test_mp3(&mp3);
    create_test_flac(&flac);
    create_test_wav(&wav);
    create_test_aiff(&aiff);
    create_test_opus(&opus);

    let png_b64 = create_sample_png_base64(64, 64);

    for audio_path in [&mp3, &flac, &wav, &aiff, &opus] {
        let initial_audio_hash = compute_audio_stream_sha256(audio_path).unwrap();
        let initial_file_hash = file_sha256(audio_path);

        let mut fields = HashMap::new();
        fields.insert("title".into(), PatchValue::Set { value: "Solaris".into() });
        fields.insert("artist".into(), PatchValue::Set { value: "Kiasmos".into() });
        fields.insert("album".into(), PatchValue::Set { value: "Blurred".into() });
        fields.insert("bpm".into(), PatchValue::Set { value: 124.5.into() });
        fields.insert("musicalKey".into(), PatchValue::Set { value: "8A".into() });
        fields.insert("recordLabel".into(), PatchValue::Set { value: "Erased Tapes".into() });
        fields.insert("isrc".into(), PatchValue::Set { value: "USRC17607839".into() });

        let mut req = make_patch_req(audio_path, fields);
        req.artwork_op = ArtworkUpdateOp {
            op: "setFront".into(),
            picture_type: Some(PictureTypeName::CoverFront),
            mime_type: Some("image/png".into()),
            description: None,
            data_base64: Some(png_b64.clone()),
            items: None,
            index: None,
        };

        let (updated, _) = write_track_atomically(&req, &settings, None).unwrap();
        assert_eq!(updated.metadata.title.as_deref(), Some("Solaris"));
        assert_eq!(updated.metadata.artist.as_deref(), Some("Kiasmos"));
        assert_eq!(updated.metadata.musical_key.as_deref(), Some("Am")); // default storage Traditional!
        assert_eq!(updated.artwork_count, 1);

        // Whole file hash MUST change because tags + artwork were embedded
        assert_ne!(file_sha256(audio_path), initial_file_hash);
        // Audio stream hash MUST remain 100% bit-exact!
        assert_eq!(
            compute_audio_stream_sha256(audio_path).unwrap(),
            initial_audio_hash,
            "Audio stream hash changed for {:?}",
            audio_path
        );
    }
}

#[test]
fn test_4_proprietary_dj_frames_and_unknown_tags_preserved_verbatim() {
    let dir = TempDir::new().unwrap();
    let mp3 = dir.path().join("serato_traktor.mp3");
    create_test_mp3(&mp3);

    // Seed MP3 with ID3v2.3 containing Serato GEOB, Traktor PRIV, UFID, ReplayGain TXXX, iTunNORM, POPM play counter, and unknown TXXX
    {
        let mut f = OpenOptions::new().read(true).write(true).open(&mp3).unwrap();
        let mut mpeg = MpegFile::read_from(&mut f, ParseOptions::new()).unwrap();
        let mut tag = Id3v2Tag::new();

        // Serato GEOB
        let geob = GeneralEncapsulatedObject::new(
            TextEncoding::Latin1,
            Some("application/octet-stream".into()),
            Some("".into()),
            Some("Serato Markers2".into()),
            vec![1, 2, 3, 4, 0xDE, 0xAD, 0xBE, 0xEF],
        );
        let _ = tag.insert(Frame::Binary(lofty::id3::v2::BinaryFrame::new(
            FrameId::Valid(Cow::Borrowed("GEOB")),
            geob.as_bytes(),
        )));

        // Traktor PRIV
        let _ = tag.insert(Frame::Private(PrivateFrame::new(
            "TRAKTOR4".into(),
            vec![9, 8, 7, 6, 5, 4],
        )));

        // UFID
        let _ = tag.insert(Frame::UniqueFileIdentifier(UniqueFileIdentifierFrame::new(
            "http://musicbrainz.org".into(),
            b"mb-id-123".to_vec(),
        )));

        // ReplayGain & Unknown custom tag
        let _ = tag.insert_user_text("REPLAYGAIN_TRACK_GAIN".into(), "-5.42 dB".into());
        let _ = tag.insert_user_text("UNKNOWN_CLUB_MARKER".into(), "KeepMeIntact".into());

        // Apple iTunNORM comment
        let _ = tag.insert(Frame::Comment(CommentFrame::new(
            TextEncoding::Latin1,
            *b"eng",
            "iTunNORM".into(),
            " 00001234 00001234".into(),
        )));

        // POPM with 42 play counter
        let _ = tag.insert(Frame::Popularimeter(PopularimeterFrame::new(
            "dj@club.local".into(),
            128,
            42,
        )));

        mpeg.set_id3v2(tag);
        f.seek(SeekFrom::Start(0)).unwrap();
        let mut opts = WriteOptions::default();
        mpeg.save_to(&mut f, opts.use_id3v23(true)).unwrap();
    }

    let audio_before = compute_audio_stream_sha256(&mp3).unwrap();
    let rec_before = read_track_record(&mp3, None);
    assert!(rec_before.properties.has_protected_dj_data);
    assert_eq!(rec_before.properties.id3v2_version.as_deref(), Some("v2.3"));

    // Now edit standard Title, Comment, and Rating (stars=5) via TagDeck writer
    let mut fields = HashMap::new();
    fields.insert("title".into(), PatchValue::Set { value: "Club Anthem".into() });
    fields.insert("comments".into(), PatchValue::Set { value: "Peak time".into() });
    fields.insert("rating".into(), PatchValue::Set { value: 5.into() });

    let req = make_patch_req(&mp3, fields);
    let settings = AppSettings::default(); // Preserve ID3v2.3!
    let (rec_after, _) = write_track_atomically(&req, &settings, None).unwrap();

    assert_eq!(rec_after.properties.id3v2_version.as_deref(), Some("v2.3"));
    assert_eq!(rec_after.metadata.title.as_deref(), Some("Club Anthem"));
    assert_eq!(rec_after.metadata.comments.as_deref(), Some("Peak time"));
    assert_eq!(rec_after.metadata.rating, Some(5));

    // Verify Serato GEOB, Traktor PRIV, UFID, ReplayGain, iTunNORM, POPM counter=42, and UNKNOWN_CLUB_MARKER all survived!
    let mut f = File::open(&mp3).unwrap();
    let mpeg = MpegFile::read_from(&mut f, ParseOptions::new()).unwrap();
    let id3 = mpeg.id3v2().unwrap();
    assert_eq!(id3.get_user_text("REPLAYGAIN_TRACK_GAIN"), Some("-5.42 dB"));
    assert_eq!(id3.get_user_text("UNKNOWN_CLUB_MARKER"), Some("KeepMeIntact"));
    assert!(id3.into_iter().any(|f| matches!(
        f,
        Frame::Comment(c) if c.description == "iTunNORM" && c.content == " 00001234 00001234"
    )));
    assert!(id3.comments().any(|c| c.description.is_empty() && c.content == "Peak time"));
    let popm = id3.into_iter().find_map(|fr| match fr {
        Frame::Popularimeter(p) => Some(p),
        _ => None,
    }).unwrap();
    assert_eq!(popm.counter, 42);
    assert_eq!(popm.rating, 255);
    assert!(rec_after.raw_tags.iter().any(|r| r.display_name.contains("Serato Markers2")));
    assert!(rec_after.raw_tags.iter().any(|r| r.key.contains("TRAKTOR4")));
    assert!(rec_after.raw_tags.iter().any(|r| r.key.contains("http://musicbrainz.org")));
    assert_eq!(compute_audio_stream_sha256(&mp3).unwrap(), audio_before);
}

#[test]
fn test_6_and_7_keys_and_validation() {
    assert_eq!(KEY_TABLE.len(), 24);
    assert_eq!(format_key("A minor", KeyNotation::Camelot), "8A");
    assert_eq!(format_key("8A", KeyNotation::OpenKey), "1m");
    assert_eq!(format_key("1d", KeyNotation::Traditional), "C");
    assert_eq!(format_key("G#m", KeyNotation::Camelot), "1A");
    assert!(lookup_key("Db major").is_some());

    let dir = TempDir::new().unwrap();
    let wav = dir.path().join("val.wav");
    create_test_wav(&wav);
    let mut bad_bpm = HashMap::new();
    bad_bpm.insert("bpm".into(), PatchValue::Set { value: 2500.0.into() });
    let err = write_track_atomically(&make_patch_req(&wav, bad_bpm), &AppSettings::default(), None).unwrap_err();
    assert!(matches!(err, TagDeckError::Validation(_)));

    let mut bad_isrc = HashMap::new();
    bad_isrc.insert("isrc".into(), PatchValue::Set { value: "INVALID".into() });
    let err2 = write_track_atomically(&make_patch_req(&wav, bad_isrc), &AppSettings::default(), None).unwrap_err();
    assert!(matches!(err2, TagDeckError::Validation(_)));
}

#[test]
fn test_8_artwork_crop_resize_conversion_and_multi_picture() {
    let png_b64 = create_sample_png_base64(800, 600);
    let res = transform_artwork(&ArtworkTransformRequest {
        data_base64: png_b64,
        crop_square: true,
        target_size: Some(500),
        output_format: "jpeg".into(),
        jpeg_quality: 85,
    })
    .unwrap();
    assert_eq!(res.width, 500);
    assert_eq!(res.height, 500);
    assert_eq!(res.mime_type, "image/jpeg");

    let dir = TempDir::new().unwrap();
    let flac = dir.path().join("multi_art.flac");
    create_test_flac(&flac);

    let mut req = make_patch_req(&flac, HashMap::new());
    req.artwork_op = ArtworkUpdateOp {
        op: "replaceAll".into(),
        items: Some(vec![
            ArtworkInputItem {
                picture_type: PictureTypeName::CoverFront,
                mime_type: res.mime_type.clone(),
                description: Some("Front".into()),
                data_base64: res.data_base64.clone(),
            },
            ArtworkInputItem {
                picture_type: PictureTypeName::CoverBack,
                mime_type: res.mime_type,
                description: Some("Back".into()),
                data_base64: res.data_base64,
            },
        ]),
        ..Default::default()
    };

    let (updated, _) = write_track_atomically(&req, &AppSettings::default(), None).unwrap();
    assert_eq!(updated.artwork_count, 2);
    let extracted = extract_artworks_from_path(&flac).unwrap();
    assert_eq!(extracted.len(), 2);
    assert_eq!(extracted[0].picture_type, PictureTypeName::CoverFront);
    assert_eq!(extracted[1].picture_type, PictureTypeName::CoverBack);
}

#[test]
#[allow(clippy::permissions_set_readonly_false)]
fn test_11_to_16_unicode_spaces_corrupt_readonly_drift_and_backups() {
    let dir = TempDir::new().unwrap();

    // 11 & 12: Unicode + Spaces in folder & filename
    let sub = dir.path().join("My DJ Folder");
    std::fs::create_dir_all(&sub).unwrap();
    let unicode_mp3 = sub.join("Canción 日本語 ÄÖÜ 01.mp3");
    create_test_mp3(&unicode_mp3);
    let mut f = HashMap::new();
    f.insert("title".into(), PatchValue::Set { value: "Año Nuevo".into() });
    let (u_rec, _) = write_track_atomically(&make_patch_req(&unicode_mp3, f), &AppSettings::default(), None).unwrap();
    assert_eq!(u_rec.metadata.title.as_deref(), Some("Año Nuevo"));

    // 13: Corrupted / truncated file handled gracefully
    let bad_file = dir.path().join("broken.mp3");
    std::fs::write(&bad_file, b"NOT_AN_AUDIO_FILE_GARBAGE_BYTES").unwrap();
    let bad_rec = read_track_record(&bad_file, None);
    assert_eq!(bad_rec.status, TrackStatusKind::Corrupted);

    // 14: Read-only file blocked pre-write & original hash untouched
    let ro_wav = dir.path().join("locked.wav");
    create_test_wav(&ro_wav);
    let ro_hash_before = file_sha256(&ro_wav);
    let mut perms = std::fs::metadata(&ro_wav).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&ro_wav, perms).unwrap();

    let mut f2 = HashMap::new();
    f2.insert("title".into(), PatchValue::Set { value: "Should Fail".into() });
    let ro_err = write_track_atomically(&make_patch_req(&ro_wav, f2), &AppSettings::default(), None).unwrap_err();
    assert!(matches!(ro_err, TagDeckError::FileReadOnly(_)));
    assert_eq!(file_sha256(&ro_wav), ro_hash_before);

    // Clear read-only so TempDir cleans up cleanly
    let mut perms2 = std::fs::metadata(&ro_wav).unwrap().permissions();
    perms2.set_readonly(false);
    std::fs::set_permissions(&ro_wav, perms2).unwrap();

    // 15: External modification drift blocked & zero .tmp leftover
    let drift_mp3 = dir.path().join("drift.mp3");
    create_test_mp3(&drift_mp3);
    let mut drift_req = make_patch_req(&drift_mp3, HashMap::new());
    drift_req.expected_modified_ms -= 10_000;
    drift_req.fields.insert("title".into(), PatchValue::Set { value: "Nope".into() });
    let drift_err = write_track_atomically(&drift_req, &AppSettings::default(), None).unwrap_err();
    assert!(matches!(drift_err, TagDeckError::ExternalModification(_)));
    let leftover_tmps: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".tagdeck.tmp"))
        .collect();
    assert!(leftover_tmps.is_empty());

    // 16: Backup creation & byte-identical restoration
    let backup_dir = dir.path().join("backups");
    let bm = BackupManager::new(backup_dir);
    let orig_hash = file_sha256(&unicode_mp3);
    let entry = bm.create_backup(&unicode_mp3, "Test snapshot").unwrap();

    let mut edit_fields = HashMap::new();
    edit_fields.insert("title".into(), PatchValue::Set { value: "Modified Title".into() });
    let (edited, _) = write_track_atomically(&make_patch_req(&unicode_mp3, edit_fields), &AppSettings::default(), None).unwrap();
    assert_eq!(edited.metadata.title.as_deref(), Some("Modified Title"));
    assert_ne!(file_sha256(&unicode_mp3), orig_hash);

    bm.restore_backup(&entry.backup_id).unwrap();
    assert_eq!(file_sha256(&unicode_mp3), orig_hash);
    let restored_rec = read_track_record(&unicode_mp3, None);
    assert_eq!(restored_rec.metadata.title.as_deref(), Some("Año Nuevo"));
}

#[test]
fn mp4_bpm_rounding_and_serato_atom_preservation() {
    let mut ilst = Ilst::new();
    let serato_ident = AtomIdent::Freeform {
        mean: Cow::Borrowed("com.serato.dj"),
        name: Cow::Borrowed("markersv2"),
    };
    let serato_payload = b"SeratoMarkersV2Payload".to_vec();
    ilst.insert(Atom::new(
        serato_ident.clone(),
        AtomData::Unknown {
            code: lofty::mp4::DataType::Other(0),
            data: serato_payload.clone(),
        },
    ));

    let (existing, raw_before, protected_before) = read_mp4(&ilst);
    assert!(!protected_before.is_empty());
    assert!(raw_before
        .iter()
        .any(|r| r.key == "----:com.serato.dj:markersv2" && r.is_protected));

    let mut fields = HashMap::new();
    fields.insert("bpm".into(), PatchValue::Set { value: 126.7.into() });
    fields.insert(
        "title".into(),
        PatchValue::Set {
            value: "MP4 Peak Mix".into(),
        },
    );

    let mut warnings = Vec::new();
    apply_mp4_patch(
        &mut ilst,
        &existing,
        &fields,
        &[],
        &ArtworkUpdateOp::default(),
        KeyNotation::Traditional,
        &mut warnings,
    )
    .unwrap();

    assert!(
        warnings.iter().any(|w| w.contains("rounded") || w.contains("127")),
        "expected BPM rounding warning, got: {:?}",
        warnings
    );

    let (after, _, protected_after) = read_mp4(&ilst);
    assert_eq!(after.title.as_deref(), Some("MP4 Peak Mix"));
    assert_eq!(after.bpm, Some(127.0));
    assert!(!protected_after.is_empty());

    let serato_atom = ilst.get(&serato_ident).expect("Serato atom must survive");
    let preserved = serato_atom.data().next().expect("Serato atom data");
    match preserved {
        AtomData::Unknown { data, .. } => assert_eq!(data, &serato_payload),
        other => panic!("unexpected Serato atom variant: {:?}", other),
    }
}
