export type AudioFormat =
  | "mp3"
  | "flac"
  | "wav"
  | "aiff"
  | "m4a"
  | "alac"
  | "ogg"
  | "opus"
  | "aac"
  | "unknown";

export type FieldSupportLevel = "supported" | "partial" | "readonly" | "unsupported";

export type MetadataFieldKey =
  | "title"
  | "artist"
  | "album"
  | "albumArtist"
  | "genre"
  | "year"
  | "releaseDate"
  | "trackNumber"
  | "totalTracks"
  | "discNumber"
  | "totalDiscs"
  | "subtitle"
  | "comments"
  | "composer"
  | "compilation"
  | "bpm"
  | "musicalKey"
  | "mixName"
  | "trackVersion"
  | "remixer"
  | "recordLabel"
  | "catalogNumber"
  | "energyLevel"
  | "mood"
  | "rating"
  | "grouping"
  | "customDjTags"
  | "trackNotes"
  | "producer"
  | "lyricist"
  | "engineer"
  | "publisher"
  | "copyright"
  | "isrc"
  | "barcode"
  | "originalArtist"
  | "originalAlbum"
  | "originalReleaseDate"
  | "website"
  | "language"
  | "musicbrainzTrackId"
  | "musicbrainzAlbumId"
  | "musicbrainzArtistId"
  | "lyrics"
  | "syncedLyrics"
  | "artwork";

export interface UnifiedMetadata {
  // Basic
  title: string | null;
  artist: string | null;
  album: string | null;
  albumArtist: string | null;
  genre: string | null;
  year: number | null;
  releaseDate: string | null;
  trackNumber: number | null;
  totalTracks: number | null;
  discNumber: number | null;
  totalDiscs: number | null;
  subtitle: string | null;
  comments: string | null;
  composer: string | null;
  compilation: boolean | null;

  // DJ
  bpm: number | null;
  musicalKey: string | null;
  mixName: string | null;
  trackVersion: string | null;
  remixer: string | null;
  recordLabel: string | null;
  catalogNumber: string | null;
  energyLevel: number | null;
  mood: string | null;
  rating: number | null;
  grouping: string | null;
  customDjTags: string | null;
  trackNotes: string | null;

  // Credits & Publishing
  producer: string | null;
  lyricist: string | null;
  engineer: string | null;
  publisher: string | null;
  copyright: string | null;
  isrc: string | null;
  barcode: string | null;
  originalArtist: string | null;
  originalAlbum: string | null;
  originalReleaseDate: string | null;
  website: string | null;
  language: string | null;
  musicbrainzTrackId: string | null;
  musicbrainzAlbumId: string | null;
  musicbrainzArtistId: string | null;

  // Lyrics
  lyrics: string | null;
  syncedLyrics: string | null;
}

export interface RawTagEntry {
  uid: string;
  key: string;
  displayName: string;
  container: string;
  valuePreview: string;
  isBinary: boolean;
  isProtected: boolean;
  protectionReason: string | null;
  byteSize: number;
  editable: boolean;
}

export type PictureTypeName =
  | "CoverFront"
  | "CoverBack"
  | "Other"
  | "Icon"
  | "OtherIcon"
  | "Leaflet"
  | "Media"
  | "LeadArtist"
  | "Artist"
  | "Conductor"
  | "Band"
  | "Composer"
  | "Lyricist"
  | "RecordingLocation"
  | "DuringRecording"
  | "DuringPerformance"
  | "ScreenCapture"
  | "BrightFish"
  | "Illustration"
  | "BandLogo"
  | "PublisherLogo";

export interface ArtworkItem {
  index: number;
  pictureType: PictureTypeName;
  mimeType: string;
  width: number | null;
  height: number | null;
  byteSize: number;
  description: string | null;
  dataBase64: string;
}

export type PatchValue<T> =
  | { action: "keep" }
  | { action: "set"; value: T }
  | { action: "clear" };

export interface RawTagMutation {
  op: "add" | "update" | "delete";
  uid?: string;
  key: string;
  value?: string;
  allowProtected?: boolean;
}

export interface ArtworkUpdateOp {
  op: "keep" | "replaceAll" | "setFront" | "removeAt" | "clearAll";
  index?: number;
  pictureType?: PictureTypeName;
  mimeType?: string;
  description?: string | null;
  dataBase64?: string;
  items?: Array<{
    pictureType: PictureTypeName;
    mimeType: string;
    description: string | null;
    dataBase64: string;
  }>;
}

export type MetadataPatchMap = Partial<{
  [K in MetadataFieldKey]: PatchValue<
    K extends keyof UnifiedMetadata ? NonNullable<UnifiedMetadata[K]> : string
  >;
}>;

export interface SaveTrackRequest {
  trackId: string;
  path: string;
  expectedModifiedMs: number;
  fields: Partial<Record<keyof UnifiedMetadata, PatchValue<string | number | boolean>>>;
  rawMutations: RawTagMutation[];
  artworkOp: ArtworkUpdateOp;
}
