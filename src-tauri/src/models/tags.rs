use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    Mp3,
    Flac,
    Wav,
    Aiff,
    M4a,
    Alac,
    Ogg,
    Opus,
    Aac,
    Unknown,
}

impl AudioFormat {
    pub fn all_supported() -> &'static [AudioFormat] {
        &[
            AudioFormat::Mp3,
            AudioFormat::Flac,
            AudioFormat::Wav,
            AudioFormat::Aiff,
            AudioFormat::M4a,
            AudioFormat::Alac,
            AudioFormat::Ogg,
            AudioFormat::Opus,
            AudioFormat::Aac,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldSupportLevel {
    Supported,
    Partial,
    Readonly,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MetadataFieldKey {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Year,
    ReleaseDate,
    TrackNumber,
    TotalTracks,
    DiscNumber,
    TotalDiscs,
    Subtitle,
    Comments,
    Composer,
    Compilation,
    Bpm,
    MusicalKey,
    MixName,
    TrackVersion,
    Remixer,
    RecordLabel,
    CatalogNumber,
    EnergyLevel,
    Mood,
    Rating,
    Grouping,
    CustomDjTags,
    TrackNotes,
    Producer,
    Lyricist,
    Engineer,
    Publisher,
    Copyright,
    Isrc,
    Barcode,
    OriginalArtist,
    OriginalAlbum,
    OriginalReleaseDate,
    Website,
    Language,
    MusicbrainzTrackId,
    MusicbrainzAlbumId,
    MusicbrainzArtistId,
    Lyrics,
    SyncedLyrics,
    Artwork,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub release_date: Option<String>,
    pub track_number: Option<u32>,
    pub total_tracks: Option<u32>,
    pub disc_number: Option<u32>,
    pub total_discs: Option<u32>,
    pub subtitle: Option<String>,
    pub comments: Option<String>,
    pub composer: Option<String>,
    pub compilation: Option<bool>,

    pub bpm: Option<f64>,
    pub musical_key: Option<String>,
    pub mix_name: Option<String>,
    pub track_version: Option<String>,
    pub remixer: Option<String>,
    pub record_label: Option<String>,
    pub catalog_number: Option<String>,
    pub energy_level: Option<u8>,
    pub mood: Option<String>,
    pub rating: Option<u8>,
    pub grouping: Option<String>,
    pub custom_dj_tags: Option<String>,
    pub track_notes: Option<String>,

    pub producer: Option<String>,
    pub lyricist: Option<String>,
    pub engineer: Option<String>,
    pub publisher: Option<String>,
    pub copyright: Option<String>,
    pub isrc: Option<String>,
    pub barcode: Option<String>,
    pub original_artist: Option<String>,
    pub original_album: Option<String>,
    pub original_release_date: Option<String>,
    pub website: Option<String>,
    pub language: Option<String>,
    pub musicbrainz_track_id: Option<String>,
    pub musicbrainz_album_id: Option<String>,
    pub musicbrainz_artist_id: Option<String>,

    pub lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawTagEntry {
    pub uid: String,
    pub key: String,
    pub display_name: String,
    pub container: String,
    pub value_preview: String,
    pub is_binary: bool,
    pub is_protected: bool,
    pub protection_reason: Option<String>,
    pub byte_size: usize,
    pub editable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PictureTypeName {
    CoverFront,
    CoverBack,
    Other,
    Icon,
    OtherIcon,
    Leaflet,
    Media,
    LeadArtist,
    Artist,
    Conductor,
    Band,
    Composer,
    Lyricist,
    RecordingLocation,
    DuringRecording,
    DuringPerformance,
    ScreenCapture,
    BrightFish,
    Illustration,
    BandLogo,
    PublisherLogo,
}

impl From<lofty::picture::PictureType> for PictureTypeName {
    fn from(pt: lofty::picture::PictureType) -> Self {
        use lofty::picture::PictureType;
        match pt {
            PictureType::CoverFront => Self::CoverFront,
            PictureType::CoverBack => Self::CoverBack,
            PictureType::Icon => Self::Icon,
            PictureType::OtherIcon => Self::OtherIcon,
            PictureType::Leaflet => Self::Leaflet,
            PictureType::Media => Self::Media,
            PictureType::LeadArtist => Self::LeadArtist,
            PictureType::Artist => Self::Artist,
            PictureType::Conductor => Self::Conductor,
            PictureType::Band => Self::Band,
            PictureType::Composer => Self::Composer,
            PictureType::Lyricist => Self::Lyricist,
            PictureType::RecordingLocation => Self::RecordingLocation,
            PictureType::DuringRecording => Self::DuringRecording,
            PictureType::DuringPerformance => Self::DuringPerformance,
            PictureType::ScreenCapture => Self::ScreenCapture,
            PictureType::BrightFish => Self::BrightFish,
            PictureType::Illustration => Self::Illustration,
            PictureType::BandLogo => Self::BandLogo,
            PictureType::PublisherLogo => Self::PublisherLogo,
            _ => Self::Other,
        }
    }
}

impl From<PictureTypeName> for lofty::picture::PictureType {
    fn from(pt: PictureTypeName) -> Self {
        use lofty::picture::PictureType;
        match pt {
            PictureTypeName::CoverFront => PictureType::CoverFront,
            PictureTypeName::CoverBack => PictureType::CoverBack,
            PictureTypeName::Other => PictureType::Other,
            PictureTypeName::Icon => PictureType::Icon,
            PictureTypeName::OtherIcon => PictureType::OtherIcon,
            PictureTypeName::Leaflet => PictureType::Leaflet,
            PictureTypeName::Media => PictureType::Media,
            PictureTypeName::LeadArtist => PictureType::LeadArtist,
            PictureTypeName::Artist => PictureType::Artist,
            PictureTypeName::Conductor => PictureType::Conductor,
            PictureTypeName::Band => PictureType::Band,
            PictureTypeName::Composer => PictureType::Composer,
            PictureTypeName::Lyricist => PictureType::Lyricist,
            PictureTypeName::RecordingLocation => PictureType::RecordingLocation,
            PictureTypeName::DuringRecording => PictureType::DuringRecording,
            PictureTypeName::DuringPerformance => PictureType::DuringPerformance,
            PictureTypeName::ScreenCapture => PictureType::ScreenCapture,
            PictureTypeName::BrightFish => PictureType::BrightFish,
            PictureTypeName::Illustration => PictureType::Illustration,
            PictureTypeName::BandLogo => PictureType::BandLogo,
            PictureTypeName::PublisherLogo => PictureType::PublisherLogo,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkItem {
    pub index: usize,
    pub picture_type: PictureTypeName,
    pub mime_type: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub byte_size: usize,
    pub description: Option<String>,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum PatchValue {
    Keep,
    Set { value: serde_json::Value },
    Clear,
}

impl PatchValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            PatchValue::Set { value } => value.as_str(),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        match self {
            PatchValue::Set { value } => value
                .as_u64()
                .map(|v| v as u32)
                .or_else(|| value.as_f64().map(|v| v.round() as u32))
                .or_else(|| value.as_str().and_then(|s| s.trim().parse::<u32>().ok())),
            _ => None,
        }
    }

    pub fn as_u8(&self) -> Option<u8> {
        self.as_u32().map(|v| v.min(255) as u8)
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            PatchValue::Set { value } => value
                .as_f64()
                .or_else(|| value.as_str().and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            PatchValue::Set { value } => value.as_bool(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawTagMutation {
    pub op: String,
    pub uid: Option<String>,
    pub key: String,
    pub value: Option<String>,
    #[serde(default)]
    pub allow_protected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkInputItem {
    pub picture_type: PictureTypeName,
    pub mime_type: String,
    pub description: Option<String>,
    pub data_base64: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkUpdateOp {
    pub op: String,
    pub index: Option<usize>,
    pub picture_type: Option<PictureTypeName>,
    pub mime_type: Option<String>,
    pub description: Option<String>,
    pub data_base64: Option<String>,
    pub items: Option<Vec<ArtworkInputItem>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveTrackRequest {
    pub track_id: String,
    pub path: String,
    pub expected_modified_ms: i64,
    pub fields: HashMap<String, PatchValue>,
    #[serde(default)]
    pub raw_mutations: Vec<RawTagMutation>,
    #[serde(default)]
    pub artwork_op: ArtworkUpdateOp,
}
