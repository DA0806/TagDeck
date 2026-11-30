import type { TrackRecord } from "./track";
import type { UnifiedMetadata } from "./metadata";

export type CaseTransformMode = "title" | "upper" | "lower" | "sentence";

export type BatchTextField =
  | "title"
  | "artist"
  | "album"
  | "albumArtist"
  | "genre"
  | "comments"
  | "composer"
  | "mixName"
  | "trackVersion"
  | "remixer"
  | "recordLabel"
  | "catalogNumber"
  | "mood"
  | "grouping"
  | "customDjTags"
  | "trackNotes"
  | "producer"
  | "lyricist"
  | "engineer"
  | "publisher"
  | "copyright";

export interface BatchPreviewRow {
  trackId: string;
  fileName: string;
  field: string;
  before: string;
  after: string;
  changed: boolean;
  warning: string | null;
}

export interface RenamePreviewRow {
  trackId: string;
  oldPath: string;
  oldFileName: string;
  newPath: string;
  newFileName: string;
  changed: boolean;
  collision: boolean;
  collisionReason: string | null;
}

export interface FilenameParseMatch {
  trackId: string;
  fileName: string;
  matched: boolean;
  extracted: Partial<UnifiedMetadata>;
}

export interface CopiedMetadataClipboard {
  sourceTrackId: string;
  sourceFileName: string;
  fields: Partial<UnifiedMetadata>;
}

export interface BatchSaveProgressEvent {
  jobId: string;
  processed: number;
  total: number;
  currentFile: string;
}

export interface BatchPreviewContext {
  tracks: TrackRecord[];
}
