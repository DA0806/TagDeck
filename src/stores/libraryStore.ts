import { create } from "zustand";
import { subscribeWithSelector } from "zustand/middleware";
import type { ImportProgressEvent, TrackRecord } from "@/types/track";

export type LibraryFilterMode = "all" | "modified" | "duplicates" | "issues";

export interface LibraryState {
  tracks: TrackRecord[];
  selectedIds: string[];
  lastAnchorId: string | null;
  searchQuery: string;
  filterMode: LibraryFilterMode;
  isImporting: boolean;
  importJobId: string | null;
  importProgress: ImportProgressEvent | null;
  statusText: string | null;
}

export interface LibraryActions {
  addTracks: (incoming: TrackRecord[]) => void;
  replaceTrack: (updated: TrackRecord) => void;
  replaceTracksBatch: (updatedList: TrackRecord[]) => void;
  removeTracks: (ids: string[]) => void;
  clearTracks: () => void;
  selectOne: (id: string) => void;
  toggleSelect: (id: string) => void;
  selectRange: (orderedIds: string[], targetId: string) => void;
  selectAll: (ids: string[]) => void;
  clearSelection: () => void;
  setSearchQuery: (query: string) => void;
  setFilterMode: (mode: LibraryFilterMode) => void;
  setImportState: (
    isImporting: boolean,
    jobId: string | null,
    progress?: ImportProgressEvent | null,
  ) => void;
  setStatusText: (text: string | null) => void;
}

export type LibraryStore = LibraryState & LibraryActions;

function recomputeDuplicates(tracks: TrackRecord[]): TrackRecord[] {
  const bySignature = new Map<string, string[]>();
  for (const t of tracks) {
    const title = (t.metadata.title ?? "").trim().toLowerCase();
    const artist = (t.metadata.artist ?? "").trim().toLowerCase();
    const sig =
      title || artist
        ? `${artist}::${title}::${Math.round(t.properties.durationMs / 1000)}`
        : `size::${t.properties.fileSizeBytes}::${t.fileName.toLowerCase()}`;
    const list = bySignature.get(sig) ?? [];
    list.push(t.id);
    bySignature.set(sig, list);
  }

  return tracks.map((t) => {
    const title = (t.metadata.title ?? "").trim().toLowerCase();
    const artist = (t.metadata.artist ?? "").trim().toLowerCase();
    const sig =
      title || artist
        ? `${artist}::${title}::${Math.round(t.properties.durationMs / 1000)}`
        : `size::${t.properties.fileSizeBytes}::${t.fileName.toLowerCase()}`;
    const group = bySignature.get(sig) ?? [];
    const isDup = group.length > 1;
    return {
      ...t,
      isDuplicateInSession: isDup,
      duplicateGroupId: isDup ? sig : null,
    };
  });
}

export const useLibraryStore = create<LibraryStore>()(
  subscribeWithSelector((set, get) => ({
    tracks: [],
    selectedIds: [],
    lastAnchorId: null,
    searchQuery: "",
    filterMode: "all",
    isImporting: false,
    importJobId: null,
    importProgress: null,
    statusText: null,

    addTracks: (incoming) => {
      const existingByPath = new Map(
        get().tracks.map((t) => [t.path.toLowerCase(), t]),
      );
      const merged = [...get().tracks];

      for (const item of incoming) {
        const key = item.path.toLowerCase();
        const existing = existingByPath.get(key);
        if (existing) {
          const idx = merged.findIndex((t) => t.id === existing.id);
          if (idx >= 0) {
            merged[idx] = { ...item, id: existing.id };
          }
        } else {
          merged.push(item);
          existingByPath.set(key, item);
        }
      }

      const deduped = recomputeDuplicates(merged);
      set({
        tracks: deduped,
        selectedIds:
          get().selectedIds.length === 0 && deduped.length > 0
            ? [deduped[0].id]
            : get().selectedIds,
        lastAnchorId:
          get().lastAnchorId ?? (deduped.length > 0 ? deduped[0].id : null),
      });
    },

    replaceTrack: (updated) => {
      const next = get().tracks.map((t) =>
        t.id === updated.id || t.path.toLowerCase() === updated.path.toLowerCase()
          ? { ...updated, id: t.id }
          : t,
      );
      set({ tracks: recomputeDuplicates(next) });
    },

    replaceTracksBatch: (updatedList) => {
      const mapById = new Map(updatedList.map((u) => [u.id, u]));
      const next = get().tracks.map((t) => mapById.get(t.id) ?? t);
      set({ tracks: recomputeDuplicates(next) });
    },

    removeTracks: (ids) => {
      const idSet = new Set(ids);
      const next = recomputeDuplicates(
        get().tracks.filter((t) => !idSet.has(t.id)),
      );
      const nextSelected = get().selectedIds.filter((id) => !idSet.has(id));
      set({
        tracks: next,
        selectedIds: nextSelected,
        lastAnchorId:
          get().lastAnchorId && idSet.has(get().lastAnchorId!)
            ? nextSelected[0] ?? null
            : get().lastAnchorId,
      });
    },

    clearTracks: () => {
      set({
        tracks: [],
        selectedIds: [],
        lastAnchorId: null,
      });
    },

    selectOne: (id) => {
      set({ selectedIds: [id], lastAnchorId: id });
    },

    toggleSelect: (id) => {
      const current = get().selectedIds;
      const exists = current.includes(id);
      const next = exists
        ? current.filter((item) => item !== id)
        : [...current, id];
      set({ selectedIds: next, lastAnchorId: id });
    },

    selectRange: (orderedIds, targetId) => {
      const anchor = get().lastAnchorId;
      if (!anchor) {
        set({ selectedIds: [targetId], lastAnchorId: targetId });
        return;
      }
      const startIdx = orderedIds.indexOf(anchor);
      const endIdx = orderedIds.indexOf(targetId);
      if (startIdx < 0 || endIdx < 0) {
        set({ selectedIds: [targetId], lastAnchorId: targetId });
        return;
      }
      const [lo, hi] = startIdx <= endIdx ? [startIdx, endIdx] : [endIdx, startIdx];
      set({ selectedIds: orderedIds.slice(lo, hi + 1) });
    },

    selectAll: (ids) => {
      set({
        selectedIds: ids,
        lastAnchorId: ids[0] ?? null,
      });
    },

    clearSelection: () => {
      set({ selectedIds: [], lastAnchorId: null });
    },

    setSearchQuery: (searchQuery) => set({ searchQuery }),
    setFilterMode: (filterMode) => set({ filterMode }),

    setImportState: (isImporting, importJobId, importProgress = null) =>
      set({ isImporting, importJobId, importProgress }),

    setStatusText: (statusText) => set({ statusText }),
  })),
);
