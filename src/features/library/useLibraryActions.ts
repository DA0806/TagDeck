import { useCallback } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { listen } from "@tauri-apps/api/event";
import { toast } from "sonner";

import { tauriCommands } from "@/services/tauriCommands";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useTranslation } from "@/i18n/useTranslation";
import type { ImportProgressEvent, TrackRecord } from "@/types/track";
import type { PatchValue, UnifiedMetadata } from "@/types/metadata";

const AUDIO_EXTENSIONS = [
  "mp3",
  "flac",
  "wav",
  "aiff",
  "aif",
  "m4a",
  "mp4",
  "ogg",
  "oga",
  "opus",
  "aac",
];

export function useLibraryActions() {
  const t = useTranslation();

  const importPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      const recursive = useSettingsStore.getState().settings.recursiveImport;
      const jobId = crypto.randomUUID();
      const lib = useLibraryStore.getState();

      lib.setImportState(true, jobId, {
        jobId,
        processed: 0,
        total: paths.length,
        currentFile: "",
        addedCount: 0,
        failedCount: 0,
      });
      lib.setStatusText(t.status.scanning);

      const unlisten = await listen<ImportProgressEvent>(
        "import://progress",
        (ev) => {
          if (ev.payload.jobId === jobId) {
            useLibraryStore.getState().setImportState(true, jobId, ev.payload);
          }
        },
      );

      try {
        const result = await tauriCommands.importPaths(paths, recursive, jobId);
        if (result.tracks.length > 0) {
          useLibraryStore.getState().addTracks(result.tracks);
        }

        const corrupted = result.tracks.filter(
          (tr) => tr.status === "corrupted" || tr.status === "unsupported",
        ).length;
        if (result.cancelled) {
          toast.info("Import cancelled");
        } else if (corrupted > 0) {
          toast.warning(
            `${result.tracks.length - corrupted} imported, ${corrupted} corrupted/unsupported`,
          );
        } else if (result.tracks.length > 0) {
          toast.success(`Loaded ${result.tracks.length} tracks`);
        } else {
          toast.info("No compatible audio files found");
        }
      } catch (err) {
        toast.error(`Import failed: ${String(err)}`);
      } finally {
        unlisten();
        useLibraryStore.getState().setImportState(false, null, null);
        useLibraryStore.getState().setStatusText(null);
      }
    },
    [t.status.scanning],
  );

  const openFilesDialog = useCallback(async () => {
    const lastDir = useSettingsStore.getState().settings.lastUsedFolder;
    const selected = await open({
      multiple: true,
      directory: false,
      defaultPath: lastDir ?? undefined,
      filters: [{ name: "Audio Files", extensions: AUDIO_EXTENSIONS }],
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    if (paths.length > 0) {
      const parent = paths[0].replace(/[/\\][^/\\]+$/, "");
      if (parent) {
        void useSettingsStore.getState().updateSettings({ lastUsedFolder: parent });
      }
      await importPaths(paths);
    }
  }, [importPaths]);

  const openFolderDialog = useCallback(async () => {
    const lastDir = useSettingsStore.getState().settings.lastUsedFolder;
    const selected = await open({
      multiple: false,
      directory: true,
      defaultPath: lastDir ?? undefined,
    });
    if (!selected || Array.isArray(selected)) return;
    void useSettingsStore.getState().updateSettings({ lastUsedFolder: selected });
    await importPaths([selected]);
  }, [importPaths]);

  const saveAllChanges = useCallback(async () => {
    const tracks = useLibraryStore.getState().tracks;
    const requests = useEditorStore.getState().buildSaveRequests(tracks);
    if (requests.length === 0) return;

    const jobId = crypto.randomUUID();
    useEditorStore.getState().setIsSaving(true);
    useLibraryStore.getState().setStatusText(t.status.saving);

    try {
      const results = await tauriCommands.saveTracksBatch(requests, jobId);
      const updatedTracks: TrackRecord[] = [];
      const succeededIds: string[] = [];
      const warnings: string[] = [];
      const failures: string[] = [];

      for (const res of results) {
        if (res.success && res.updatedTrack) {
          updatedTracks.push(res.updatedTrack);
          succeededIds.push(res.trackId);
          warnings.push(...res.warnings);
        } else {
          failures.push(`${res.path}: ${res.errorMessage ?? "Failed"}`);
        }
      }

      if (updatedTracks.length > 0) {
        useLibraryStore.getState().replaceTracksBatch(updatedTracks);
        useEditorStore.getState().discardTrackDrafts(succeededIds);
      }

      if (failures.length === 0 && warnings.length === 0) {
        toast.success(`${t.status.savedSuccess} (${succeededIds.length})`);
      } else if (failures.length === 0) {
        toast.warning(`${succeededIds.length} saved: ${warnings[0]}`);
      } else {
        toast.error(
          `${succeededIds.length} saved, ${failures.length} failed. ${failures[0]}`,
        );
      }
    } catch (err) {
      toast.error(`Save error: ${String(err)}`);
    } finally {
      useEditorStore.getState().setIsSaving(false);
      useLibraryStore.getState().setStatusText(null);
    }
  }, [t.status.savedSuccess, t.status.saving]);

  const reloadTracks = useCallback(async (tracksToReload: TrackRecord[]) => {
    const updated: TrackRecord[] = [];
    for (const tr of tracksToReload) {
      try {
        const fresh = await tauriCommands.reloadTrack(tr.id, tr.path);
        updated.push(fresh);
      } catch (err) {
        toast.error(`Failed reloading ${tr.fileName}: ${String(err)}`);
      }
    }
    if (updated.length > 0) {
      useLibraryStore.getState().replaceTracksBatch(updated);
      useEditorStore
        .getState()
        .discardTrackDrafts(updated.map((u) => u.id));
      toast.success(`Reloaded ${updated.length} track(s)`);
    }
  }, []);

  const revealTrack = useCallback(async (path: string) => {
    try {
      await revealItemInDir(path);
    } catch (err) {
      toast.error(`Unable to open location: ${String(err)}`);
    }
  }, []);

  const copyPath = useCallback(async (path: string) => {
    try {
      await navigator.clipboard.writeText(path);
      toast.success("Path copied to clipboard");
    } catch {
      toast.error("Failed to copy path");
    }
  }, []);

  const copyMetadata = useCallback((track: TrackRecord) => {
    const fields: Partial<UnifiedMetadata> = { ...track.metadata };
    useEditorStore.getState().setClipboard({
      sourceTrackId: track.id,
      sourceFileName: track.fileName,
      fields,
    });
    toast.success(`Copied tags from ${track.fileName}`);
  }, []);

  const pasteMetadata = useCallback((targets: TrackRecord[]) => {
    const clip = useEditorStore.getState().clipboard;
    if (!clip || targets.length === 0) return;

    const tracksById = new Map(
      useLibraryStore.getState().tracks.map((tr) => [tr.id, tr]),
    );
    const updates: Array<{
      trackId: string;
      field: keyof UnifiedMetadata;
      patch: PatchValue<string | number | boolean>;
    }> = [];

    const skipKeys = new Set<keyof UnifiedMetadata>([
      "title",
      "trackNumber",
      "isrc",
      "musicbrainzTrackId",
    ]);

    for (const target of targets) {
      for (const [k, v] of Object.entries(clip.fields)) {
        const field = k as keyof UnifiedMetadata;
        if (skipKeys.has(field)) continue;
        if (v !== null && v !== undefined && v !== "") {
          updates.push({
            trackId: target.id,
            field,
            patch: { action: "set", value: v },
          });
        }
      }
    }

    useEditorStore.getState().setBatchFields(updates, tracksById);
    toast.success(`Pasted metadata onto ${targets.length} track(s)`);
  }, []);

  const removeTracksFromSession = useCallback(async (tracksToRemove: TrackRecord[]) => {
    const ids = tracksToRemove.map((tr) => tr.id);
    const paths = tracksToRemove.map((tr) => tr.path);
    useEditorStore.getState().discardTrackDrafts(ids);
    useLibraryStore.getState().removeTracks(ids);
    try {
      await tauriCommands.removeSessionPaths(paths);
    } catch {
      // Ignore if session cleanup fails
    }
  }, []);

  return {
    importPaths,
    openFilesDialog,
    openFolderDialog,
    saveAllChanges,
    reloadTracks,
    revealTrack,
    copyPath,
    copyMetadata,
    pasteMetadata,
    removeTracksFromSession,
  };
}
