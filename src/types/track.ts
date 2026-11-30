import type { AudioFormat, RawTagEntry, UnifiedMetadata } from "./metadata";

export type TrackStatusKind = "ok" | "readonly" | "corrupted" | "unsupported";

export interface AudioProperties {
  durationMs: number;
  format: AudioFormat;
  codec: string;
  bitrateKbps: number | null;
  sampleRateHz: number | null;
  bitDepth: number | null;
  channels: number | null;
  fileSizeBytes: number;
  tagVersion: string | null;
  id3v2Version: "v2.2" | "v2.3" | "v2.4" | null;
  modifiedAtMs: number;
  hasProtectedDjData: boolean;
  protectedSummary: string[];
}

export interface TrackRecord {
  id: string;
  path: string;
  fileName: string;
  folderPath: string;
  extension: string;
  status: TrackStatusKind;
  statusMessage: string | null;
  isDuplicateInSession: boolean;
  duplicateGroupId: string | null;
  isReadOnlyFile: boolean;
  artworkCount: number;
  thumbnailDataUrl: string | null;
  metadata: UnifiedMetadata;
  properties: AudioProperties;
  rawTags: RawTagEntry[];
}

export interface ImportProgressEvent {
  jobId: string;
  processed: number;
  total: number;
  currentFile: string;
  addedCount: number;
  failedCount: number;
}

export interface ImportResult {
  tracks: TrackRecord[];
  skippedDuplicates: number;
  errors: Array<{ path: string; message: string }>;
  cancelled: boolean;
}

export interface SaveResultItem {
  trackId: string;
  path: string;
  success: boolean;
  errorCode: string | null;
  errorMessage: string | null;
  warnings: string[];
  backupId: string | null;
  updatedTrack: TrackRecord | null;
}

export interface BackupEntry {
  backupId: string;
  originalPath: string;
  backupPath: string;
  fileName: string;
  createdAtMs: number;
  fileSizeBytes: number;
  reason: string;
}
