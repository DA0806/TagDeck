use std::collections::HashMap;

use crate::models::settings::FormatCapabilityMatrix;
use crate::models::tags::{AudioFormat, FieldSupportLevel, MetadataFieldKey};
use crate::models::settings::FieldCapabilityInfo;

fn cap(level: FieldSupportLevel, target: &str, note: Option<&str>) -> FieldCapabilityInfo {
    FieldCapabilityInfo {
        level,
        target_tag: target.to_string(),
        note: note.map(|s| s.to_string()),
    }
}

fn all_fields() -> &'static [MetadataFieldKey] {
    use MetadataFieldKey::*;
    &[
        Title, Artist, Album, AlbumArtist, Genre, Year, ReleaseDate,
        TrackNumber, TotalTracks, DiscNumber, TotalDiscs, Subtitle, Comments, Composer, Compilation,
        Bpm, MusicalKey, MixName, TrackVersion, Remixer, RecordLabel, CatalogNumber,
        EnergyLevel, Mood, Rating, Grouping, CustomDjTags, TrackNotes,
        Producer, Lyricist, Engineer, Publisher, Copyright, Isrc, Barcode,
        OriginalArtist, OriginalAlbum, OriginalReleaseDate, Website, Language,
        MusicbrainzTrackId, MusicbrainzAlbumId, MusicbrainzArtistId,
        Lyrics, SyncedLyrics, Artwork,
    ]
}

fn build_id3v2_map(is_wav: bool) -> HashMap<MetadataFieldKey, FieldCapabilityInfo> {
    use FieldSupportLevel::*;
    use MetadataFieldKey::*;

    let mut m = HashMap::new();
    let wav_note = if is_wav {
        Some("Stored in ID3v2 chunk; RIFF INFO only syncs core 7 fields")
    } else {
        None
    };
    let wav_extra = if is_wav { Partial } else { Supported };

    m.insert(Title, cap(Supported, if is_wav { "ID3v2 TIT2 + RIFF INAM" } else { "ID3v2 TIT2" }, None));
    m.insert(Artist, cap(Supported, if is_wav { "ID3v2 TPE1 + RIFF IART" } else { "ID3v2 TPE1" }, None));
    m.insert(Album, cap(Supported, if is_wav { "ID3v2 TALB + RIFF IPRD" } else { "ID3v2 TALB" }, None));
    m.insert(AlbumArtist, cap(wav_extra, "ID3v2 TPE2", wav_note));
    m.insert(Genre, cap(Supported, if is_wav { "ID3v2 TCON + RIFF IGNR" } else { "ID3v2 TCON" }, None));
    m.insert(Year, cap(Supported, if is_wav { "ID3v2 TDRC/TYER + RIFF ICRD" } else { "ID3v2 TDRC/TYER" }, None));
    m.insert(ReleaseDate, cap(wav_extra, "ID3v2 TDRC (v2.4) / TYER+TDAT (v2.3)", wav_note));
    m.insert(TrackNumber, cap(Supported, if is_wav { "ID3v2 TRCK + RIFF ITRK" } else { "ID3v2 TRCK" }, None));
    m.insert(TotalTracks, cap(wav_extra, "ID3v2 TRCK (N/Total)", wav_note));
    m.insert(DiscNumber, cap(wav_extra, "ID3v2 TPOS", wav_note));
    m.insert(TotalDiscs, cap(wav_extra, "ID3v2 TPOS (N/Total)", wav_note));
    m.insert(Subtitle, cap(wav_extra, "ID3v2 TIT3", wav_note));
    m.insert(Comments, cap(Supported, if is_wav { "ID3v2 COMM + RIFF ICMT" } else { "ID3v2 COMM" }, None));
    m.insert(Composer, cap(wav_extra, "ID3v2 TCOM", wav_note));
    m.insert(Compilation, cap(Partial, "ID3v2 TCMP", Some("Non-standard iTunes/DJ frame supported by Rekordbox, Serato, and Traktor")));
    m.insert(Bpm, cap(wav_extra, "ID3v2 TBPM", wav_note));
    m.insert(MusicalKey, cap(wav_extra, "ID3v2 TKEY", wav_note));
    m.insert(MixName, cap(Partial, "ID3v2 TXXX:MIXNAME", Some("Stored as TXXX user frame")));
    m.insert(TrackVersion, cap(Partial, "ID3v2 TXXX:VERSION", Some("Stored as TXXX user frame")));
    m.insert(Remixer, cap(wav_extra, "ID3v2 TPE4", wav_note));
    m.insert(RecordLabel, cap(Partial, "ID3v2 TPUB", Some("Shares TPUB frame with Publisher in ID3v2")));
    m.insert(CatalogNumber, cap(Partial, "ID3v2 TXXX:CATALOGNUMBER", Some("Stored as TXXX user frame")));
    m.insert(EnergyLevel, cap(Partial, "ID3v2 TXXX:ENERGYLEVEL", Some("Non-standard DJ tag; stored as TXXX:ENERGYLEVEL")));
    m.insert(Mood, cap(wav_extra, "ID3v2 TMOO / TXXX:MOOD", wav_note));
    m.insert(Rating, cap(Partial, "ID3v2 POPM", Some("Mapped 1-5 stars to POPM 1/64/128/196/255; preserves existing counter")));
    m.insert(Grouping, cap(wav_extra, "ID3v2 TIT1 / GRP1", wav_note));
    m.insert(CustomDjTags, cap(Partial, "ID3v2 TXXX:DJTAGS", Some("Stored as TXXX user frame")));
    m.insert(TrackNotes, cap(Partial, "ID3v2 TXXX:TRACK_NOTES", Some("Stored as TXXX user frame")));
    m.insert(Producer, cap(Partial, "ID3v2 TXXX:PRODUCER / TIPL", Some("Stored as TXXX:PRODUCER")));
    m.insert(Lyricist, cap(wav_extra, "ID3v2 TEXT", wav_note));
    m.insert(Engineer, cap(Partial, "ID3v2 TXXX:ENGINEER", Some("Stored as TXXX user frame")));
    m.insert(Publisher, cap(Partial, "ID3v2 TPUB", Some("Shares TPUB frame with Record Label in ID3v2")));
    m.insert(Copyright, cap(Supported, if is_wav { "ID3v2 TCOP + RIFF ICOP" } else { "ID3v2 TCOP" }, None));
    m.insert(Isrc, cap(wav_extra, "ID3v2 TSRC", wav_note));
    m.insert(Barcode, cap(Partial, "ID3v2 TXXX:BARCODE", Some("Stored as TXXX user frame")));
    m.insert(OriginalArtist, cap(wav_extra, "ID3v2 TOPE", wav_note));
    m.insert(OriginalAlbum, cap(wav_extra, "ID3v2 TOAL", wav_note));
    m.insert(OriginalReleaseDate, cap(wav_extra, "ID3v2 TDOR / TORY", wav_note));
    m.insert(Website, cap(wav_extra, "ID3v2 WOAR / WXXX", wav_note));
    m.insert(Language, cap(wav_extra, "ID3v2 TLAN", wav_note));
    m.insert(MusicbrainzTrackId, cap(Partial, "ID3v2 TXXX:MusicBrainz Release Track Id", Some("Stored as MusicBrainz TXXX frame")));
    m.insert(MusicbrainzAlbumId, cap(Partial, "ID3v2 TXXX:MusicBrainz Album Id", Some("Stored as MusicBrainz TXXX frame")));
    m.insert(MusicbrainzArtistId, cap(Partial, "ID3v2 TXXX:MusicBrainz Artist Id", Some("Stored as MusicBrainz TXXX frame")));
    m.insert(Lyrics, cap(wav_extra, "ID3v2 USLT", wav_note));
    m.insert(SyncedLyrics, cap(Partial, "ID3v2 SYLT", Some("Parsed/written as millisecond LRC lines in SYLT")));
    m.insert(Artwork, cap(wav_extra, "ID3v2 APIC", if is_wav { Some("Embedded in WAV ID3v2 chunk; some legacy players ignore WAV APIC") } else { None }));
    m
}

fn build_vorbis_map(format_label: &str) -> HashMap<MetadataFieldKey, FieldCapabilityInfo> {
    use FieldSupportLevel::*;
    use MetadataFieldKey::*;

    let mut m = HashMap::new();
    let vc = |k: &str| format!("{} {}", format_label, k);
    m.insert(Title, cap(Supported, &vc("TITLE"), None));
    m.insert(Artist, cap(Supported, &vc("ARTIST"), None));
    m.insert(Album, cap(Supported, &vc("ALBUM"), None));
    m.insert(AlbumArtist, cap(Supported, &vc("ALBUMARTIST"), None));
    m.insert(Genre, cap(Supported, &vc("GENRE"), None));
    m.insert(Year, cap(Supported, &vc("DATE / YEAR"), None));
    m.insert(ReleaseDate, cap(Supported, &vc("DATE"), None));
    m.insert(TrackNumber, cap(Supported, &vc("TRACKNUMBER"), None));
    m.insert(TotalTracks, cap(Supported, &vc("TRACKTOTAL"), None));
    m.insert(DiscNumber, cap(Supported, &vc("DISCNUMBER"), None));
    m.insert(TotalDiscs, cap(Supported, &vc("DISCTOTAL"), None));
    m.insert(Subtitle, cap(Supported, &vc("SUBTITLE"), None));
    m.insert(Comments, cap(Supported, &vc("COMMENT"), None));
    m.insert(Composer, cap(Supported, &vc("COMPOSER"), None));
    m.insert(Compilation, cap(Supported, &vc("COMPILATION"), None));
    m.insert(Bpm, cap(Supported, &vc("BPM"), None));
    m.insert(MusicalKey, cap(Supported, &vc("INITIALKEY"), None));
    m.insert(MixName, cap(Supported, &vc("MIXNAME"), None));
    m.insert(TrackVersion, cap(Supported, &vc("VERSION"), None));
    m.insert(Remixer, cap(Supported, &vc("REMIXER"), None));
    m.insert(RecordLabel, cap(Supported, &vc("LABEL"), None));
    m.insert(CatalogNumber, cap(Supported, &vc("CATALOGNUMBER"), None));
    m.insert(EnergyLevel, cap(Partial, &vc("ENERGYLEVEL"), Some("De facto DJ Vorbis comment key")));
    m.insert(Mood, cap(Supported, &vc("MOOD"), None));
    m.insert(Rating, cap(Partial, &vc("RATING"), Some("Stored as 20..100 integer scale")));
    m.insert(Grouping, cap(Supported, &vc("GROUPING"), None));
    m.insert(CustomDjTags, cap(Partial, &vc("DJTAGS"), Some("Stored as Vorbis comment DJTAGS")));
    m.insert(TrackNotes, cap(Partial, &vc("TRACK_NOTES"), Some("Stored as Vorbis comment TRACK_NOTES")));
    m.insert(Producer, cap(Supported, &vc("PRODUCER"), None));
    m.insert(Lyricist, cap(Supported, &vc("LYRICIST"), None));
    m.insert(Engineer, cap(Supported, &vc("ENGINEER"), None));
    m.insert(Publisher, cap(Supported, &vc("PUBLISHER"), None));
    m.insert(Copyright, cap(Supported, &vc("COPYRIGHT"), None));
    m.insert(Isrc, cap(Supported, &vc("ISRC"), None));
    m.insert(Barcode, cap(Supported, &vc("BARCODE"), None));
    m.insert(OriginalArtist, cap(Supported, &vc("ORIGINALARTIST"), None));
    m.insert(OriginalAlbum, cap(Supported, &vc("ORIGINALALBUM"), None));
    m.insert(OriginalReleaseDate, cap(Supported, &vc("ORIGINALDATE"), None));
    m.insert(Website, cap(Supported, &vc("WEBSITE"), None));
    m.insert(Language, cap(Supported, &vc("LANGUAGE"), None));
    m.insert(MusicbrainzTrackId, cap(Supported, &vc("MUSICBRAINZ_TRACKID"), None));
    m.insert(MusicbrainzAlbumId, cap(Supported, &vc("MUSICBRAINZ_ALBUMID"), None));
    m.insert(MusicbrainzArtistId, cap(Supported, &vc("MUSICBRAINZ_ARTISTID"), None));
    m.insert(Lyrics, cap(Supported, &vc("LYRICS"), None));
    m.insert(SyncedLyrics, cap(Partial, &vc("SYNCEDLYRICS"), Some("Stored as LRC text in SYNCEDLYRICS")));
    m.insert(
        Artwork,
        cap(
            Supported,
            if format_label == "FLAC" {
                "FLAC PICTURE Block"
            } else {
                "Vorbis METADATA_BLOCK_PICTURE"
            },
            None,
        ),
    );
    m
}

fn build_mp4_map() -> HashMap<MetadataFieldKey, FieldCapabilityInfo> {
    use FieldSupportLevel::*;
    use MetadataFieldKey::*;

    let mut m = HashMap::new();
    let ff = |k: &str| format!("MP4 ----:com.apple.iTunes:{}", k);
    m.insert(Title, cap(Supported, "MP4 ©nam", None));
    m.insert(Artist, cap(Supported, "MP4 ©ART", None));
    m.insert(Album, cap(Supported, "MP4 ©alb", None));
    m.insert(AlbumArtist, cap(Supported, "MP4 aART", None));
    m.insert(Genre, cap(Supported, "MP4 ©gen", None));
    m.insert(Year, cap(Supported, "MP4 ©day", None));
    m.insert(ReleaseDate, cap(Supported, "MP4 ©day", None));
    m.insert(TrackNumber, cap(Supported, "MP4 trkn", None));
    m.insert(TotalTracks, cap(Supported, "MP4 trkn", None));
    m.insert(DiscNumber, cap(Supported, "MP4 disk", None));
    m.insert(TotalDiscs, cap(Supported, "MP4 disk", None));
    m.insert(Subtitle, cap(Partial, &ff("SUBTITLE"), Some("Stored as iTunes freeform atom")));
    m.insert(Comments, cap(Supported, "MP4 ©cmt", None));
    m.insert(Composer, cap(Supported, "MP4 ©wrt", None));
    m.insert(Compilation, cap(Supported, "MP4 cpil", None));
    m.insert(Bpm, cap(Partial, "MP4 tmpo", Some("MP4 tmpo is a 16-bit integer; decimal BPM values are rounded on save")));
    m.insert(MusicalKey, cap(Partial, &ff("initialkey"), Some("Freeform atom read by Rekordbox/Serato/Traktor")));
    m.insert(MixName, cap(Partial, &ff("MIXNAME"), Some("Stored as iTunes freeform atom")));
    m.insert(TrackVersion, cap(Partial, &ff("VERSION"), Some("Stored as iTunes freeform atom")));
    m.insert(Remixer, cap(Partial, &ff("REMIXER"), Some("Stored as iTunes freeform atom")));
    m.insert(RecordLabel, cap(Partial, &ff("LABEL"), Some("Stored as iTunes freeform atom")));
    m.insert(CatalogNumber, cap(Partial, &ff("CATALOGNUMBER"), Some("Stored as iTunes freeform atom")));
    m.insert(EnergyLevel, cap(Partial, &ff("ENERGYLEVEL"), Some("Stored as iTunes freeform atom")));
    m.insert(Mood, cap(Partial, &ff("MOOD"), Some("Stored as iTunes freeform atom")));
    m.insert(Rating, cap(Partial, &ff("RATING"), Some("Stored as iTunes freeform atom (20..100)")));
    m.insert(Grouping, cap(Supported, "MP4 ©grp", None));
    m.insert(CustomDjTags, cap(Partial, &ff("DJTAGS"), Some("Stored as iTunes freeform atom")));
    m.insert(TrackNotes, cap(Partial, &ff("TRACK_NOTES"), Some("Stored as iTunes freeform atom")));
    m.insert(Producer, cap(Partial, &ff("PRODUCER"), Some("Stored as iTunes freeform atom")));
    m.insert(Lyricist, cap(Partial, &ff("LYRICIST"), Some("Stored as iTunes freeform atom")));
    m.insert(Engineer, cap(Partial, &ff("ENGINEER"), Some("Stored as iTunes freeform atom")));
    m.insert(Publisher, cap(Partial, &ff("PUBLISHER"), Some("Stored as iTunes freeform atom")));
    m.insert(Copyright, cap(Supported, "MP4 cprt", None));
    m.insert(Isrc, cap(Partial, &ff("ISRC"), Some("Stored as iTunes freeform atom")));
    m.insert(Barcode, cap(Partial, &ff("BARCODE"), Some("Stored as iTunes freeform atom")));
    m.insert(OriginalArtist, cap(Partial, &ff("ORIGINALARTIST"), Some("Stored as iTunes freeform atom")));
    m.insert(OriginalAlbum, cap(Partial, &ff("ORIGINALALBUM"), Some("Stored as iTunes freeform atom")));
    m.insert(OriginalReleaseDate, cap(Partial, &ff("ORIGINALDATE"), Some("Stored as iTunes freeform atom")));
    m.insert(Website, cap(Partial, &ff("WEBSITE"), Some("Stored as iTunes freeform atom")));
    m.insert(Language, cap(Partial, &ff("LANGUAGE"), Some("Stored as iTunes freeform atom")));
    m.insert(MusicbrainzTrackId, cap(Partial, &ff("MusicBrainz Track Id"), Some("Stored as iTunes freeform atom")));
    m.insert(MusicbrainzAlbumId, cap(Partial, &ff("MusicBrainz Album Id"), Some("Stored as iTunes freeform atom")));
    m.insert(MusicbrainzArtistId, cap(Partial, &ff("MusicBrainz Artist Id"), Some("Stored as iTunes freeform atom")));
    m.insert(Lyrics, cap(Supported, "MP4 ©lyr", None));
    m.insert(SyncedLyrics, cap(Partial, &ff("SYNCEDLYRICS"), Some("Stored as LRC text freeform atom")));
    m.insert(Artwork, cap(Supported, "MP4 covr", None));
    m
}

fn build_readonly_map(note: &str) -> HashMap<MetadataFieldKey, FieldCapabilityInfo> {
    let mut m = HashMap::new();
    for &field in all_fields() {
        m.insert(
            field,
            cap(FieldSupportLevel::Readonly, "ADTS Stream (No Container)", Some(note)),
        );
    }
    m
}

pub fn build_capability_matrix() -> FormatCapabilityMatrix {
    let mut matrix = HashMap::new();
    matrix.insert(AudioFormat::Mp3, build_id3v2_map(false));
    matrix.insert(AudioFormat::Aiff, build_id3v2_map(false));
    matrix.insert(AudioFormat::Wav, build_id3v2_map(true));
    matrix.insert(AudioFormat::Flac, build_vorbis_map("FLAC"));
    matrix.insert(AudioFormat::Ogg, build_vorbis_map("OGG"));
    matrix.insert(AudioFormat::Opus, build_vorbis_map("Opus"));
    matrix.insert(AudioFormat::M4a, build_mp4_map());
    matrix.insert(AudioFormat::Alac, build_mp4_map());
    matrix.insert(
        AudioFormat::Aac,
        build_readonly_map("Raw ADTS .aac lacks a standard container tag block; remux losslessly to .m4a for full tag support"),
    );

    let mut unknown = HashMap::new();
    for &field in all_fields() {
        unknown.insert(field, cap(FieldSupportLevel::Unsupported, "Unsupported", None));
    }
    matrix.insert(AudioFormat::Unknown, unknown);
    matrix
}
