import type { AudioFormat, FieldSupportLevel, MetadataFieldKey } from "./metadata";

export interface FieldCapabilityInfo {
  level: FieldSupportLevel;
  targetTag: string;
  note: string | null;
}

export type FormatCapabilityMatrix = Record<
  AudioFormat,
  Record<MetadataFieldKey, FieldCapabilityInfo>
>;

export type KeyNotation = "traditional" | "camelot" | "openKey";
export type Id3VersionPolicy = "preserve" | "v23" | "v24";
export type BackupPolicy = "never" | "batchOnly" | "always";
export type ThemeMode = "dark" | "light";
export type AppLanguage = "es" | "en";
export type ArtworkPresetSize = 500 | 1000 | 1400 | 3000;

export type TableColumnId =
  | "artwork"
  | "title"
  | "artist"
  | "album"
  | "genre"
  | "bpm"
  | "key"
  | "duration"
  | "format"
  | "bitrate"
  | "year"
  | "status";

import type { WaveformMode } from "../features/player/waveform/types";

export interface AppSettings {
  theme: ThemeMode;
  language: AppLanguage;
  keyDisplayNotation: KeyNotation;
  keyStorageNotation: KeyNotation;
  id3VersionPolicy: Id3VersionPolicy;
  backupPolicy: BackupPolicy;
  defaultArtworkSize: ArtworkPresetSize;
  visibleColumns: TableColumnId[];
  recursiveImport: boolean;
  lastUsedFolder: string | null;
  playerVolume: number;
  playerMuted: boolean;
  waveformColorMode: WaveformMode;
}
