import { invoke } from "@tauri-apps/api/core";
import type { FormatCapabilityMatrix, AppSettings } from "@/types/settings";
import type {
  ArtworkItem,
  PictureTypeName,
  SaveTrackRequest,
} from "@/types/metadata";
import type {
  BackupEntry,
  ImportResult,
  SaveResultItem,
  TrackRecord,
} from "@/types/track";

export interface ArtworkTransformRequest {
  dataBase64: string;
  cropSquare: boolean;
  targetSize: number | null;
  outputFormat: "jpeg" | "png";
  jpegQuality: number;
}

export interface ArtworkTransformResponse {
  mimeType: string;
  width: number;
  height: number;
  byteSize: number;
  dataBase64: string;
}

export interface RenameFileRequest {
  trackId: string;
  oldPath: string;
  newFileName: string;
  createBackup: boolean;
}

export interface RenameFileResult {
  trackId: string;
  oldPath: string;
  newPath: string;
  success: boolean;
  errorMessage: string | null;
  updatedTrack: TrackRecord | null;
}

import type { WaveformStartResponse } from "../features/player/waveform/types";

export interface PlaybackStatus {
  trackId: string | null;
  path: string | null;
  isPlaying: boolean;
  isPaused: boolean;
  ended: boolean;
  canSeek: boolean;
  positionMs: number;
  durationMs: number;
  sampleRateHz: number | null;
  channels: number | null;
  volume: number;
  muted: boolean;
  mode: "native" | "webview" | "none";
  playbackGeneration: number;
  seekGeneration: number;
  error: string | null;
}

export const tauriCommands = {
  getCapabilitiesMatrix: () =>
    invoke<FormatCapabilityMatrix>("get_capabilities_matrix"),

  getSettings: () => invoke<AppSettings>("get_settings"),

  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("update_settings", { settings }),

  importPaths: (paths: string[], recursive: boolean, jobId: string) =>
    invoke<ImportResult>("import_paths", { paths, recursive, jobId }),

  cancelImportJob: (jobId: string) =>
    invoke<void>("cancel_import_job", { jobId }),

  reloadTrack: (trackId: string, path: string) =>
    invoke<TrackRecord>("reload_track", { trackId, path }),

  removeSessionPaths: (paths: string[]) =>
    invoke<void>("remove_session_paths", { paths }),

  saveTracksBatch: (requests: SaveTrackRequest[], jobId: string) =>
    invoke<SaveResultItem[]>("save_tracks_batch", { requests, jobId }),

  convertId3Version: (
    trackId: string,
    path: string,
    targetVersion: "v23" | "v24",
    expectedModifiedMs: number,
  ) =>
    invoke<SaveResultItem>("convert_id3_version", {
      trackId,
      path,
      targetVersion,
      expectedModifiedMs,
    }),

  renameFilesBatch: (requests: RenameFileRequest[]) =>
    invoke<RenameFileResult[]>("rename_files_batch", { requests }),

  getTrackArtworks: (path: string) =>
    invoke<ArtworkItem[]>("get_track_artworks", { path }),

  inspectImageBytes: (dataBase64: string) =>
    invoke<ArtworkTransformResponse>("inspect_image_bytes", { dataBase64 }),

  readImageFile: (imagePath: string) =>
    invoke<ArtworkTransformResponse>("read_image_file", { imagePath }),

  exportArtworkFile: (dataBase64: string, destPath: string) =>
    invoke<void>("export_artwork_file", { dataBase64, destPath }),

  transformArtwork: (request: ArtworkTransformRequest) =>
    invoke<ArtworkTransformResponse>("transform_artwork", { request }),

  listBackups: (originalPath?: string) =>
    invoke<BackupEntry[]>("list_backups", { originalPath: originalPath ?? null }),

  restoreBackup: (backupId: string) =>
    invoke<TrackRecord>("restore_backup", { backupId }),

  deleteBackup: (backupId: string) =>
    invoke<void>("delete_backup", { backupId }),

  playerLoadAndPlay: (trackId: string, path: string, volume: number, muted: boolean) =>
    invoke<PlaybackStatus>("player_load_and_play", { trackId, path, volume, muted }),

  playerTogglePlayPause: () => invoke<PlaybackStatus>("player_toggle_play_pause"),

  playerStop: () => invoke<PlaybackStatus>("player_stop"),

  playerSeek: (positionMs: number, trackId?: string | null) =>
    invoke<PlaybackStatus>("player_seek", {
      positionMs,
      trackId: trackId ?? null,
    }),

  playerSetVolume: (volume: number, muted: boolean) =>
    invoke<PlaybackStatus>("player_set_volume", { volume, muted }),

  playerGetStatus: () => invoke<PlaybackStatus>("player_get_status"),

  startTrackWaveform: (
    trackId: string,
    path: string,
    durationMs: number,
    requestId: string,
    bins?: number,
  ) =>
    invoke<WaveformStartResponse>("start_track_waveform", {
      trackId,
      path,
      durationMs,
      requestId,
      bins: bins ?? null,
    }),

  cancelTrackWaveform: (requestId?: string | null) =>
    invoke<void>("cancel_track_waveform", { requestId: requestId ?? null }),

  allowAudioAssetFile: (path: string) =>
    invoke<string>("allow_audio_asset_file", { path }),
};

export async function startTrackWaveform(
  trackId: string,
  path: string,
  durationMs: number,
  requestId: string,
  bins?: number,
): Promise<WaveformStartResponse> {
  return tauriCommands.startTrackWaveform(trackId, path, durationMs, requestId, bins);
}

export async function cancelTrackWaveform(requestId?: string | null): Promise<void> {
  return tauriCommands.cancelTrackWaveform(requestId);
}

export async function allowAudioAssetFile(path: string): Promise<string> {
  return tauriCommands.allowAudioAssetFile(path);
}

export type { PictureTypeName };
