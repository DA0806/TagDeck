import { create } from "zustand";
import { subscribeWithSelector } from "zustand/middleware";
import type {
  ArtworkUpdateOp,
  PatchValue,
  RawTagMutation,
  SaveTrackRequest,
  UnifiedMetadata,
} from "@/types/metadata";
import type { TrackRecord } from "@/types/track";
import type { CopiedMetadataClipboard } from "@/types/batch";

export interface TrackDraft {
  fields: Partial<
    Record<keyof UnifiedMetadata, PatchValue<string | number | boolean>>
  >;
  rawMutations: RawTagMutation[];
  artworkOp: ArtworkUpdateOp;
}

type DraftMap = Record<string, TrackDraft>;

export interface EditorState {
  drafts: DraftMap;
  undoStack: DraftMap[];
  redoStack: DraftMap[];
  isSaving: boolean;
  clipboard: CopiedMetadataClipboard | null;
}

export interface EditorActions {
  setFieldForTracks: (
    trackIds: string[],
    field: keyof UnifiedMetadata,
    patch: PatchValue<string | number | boolean>,
    tracksById: Map<string, TrackRecord>,
  ) => void;
  setBatchFields: (
    updates: Array<{
      trackId: string;
      field: keyof UnifiedMetadata;
      patch: PatchValue<string | number | boolean>;
    }>,
    tracksById: Map<string, TrackRecord>,
  ) => void;
  addRawMutation: (trackId: string, mutation: RawTagMutation) => void;
  setArtworkOp: (trackIds: string[], artworkOp: ArtworkUpdateOp) => void;
  discardTrackDrafts: (trackIds: string[]) => void;
  discardAll: () => void;
  undo: () => void;
  redo: () => void;
  setIsSaving: (isSaving: boolean) => void;
  setClipboard: (clipboard: CopiedMetadataClipboard | null) => void;
  buildSaveRequests: (tracks: TrackRecord[]) => SaveTrackRequest[];
}

export type EditorStore = EditorState & EditorActions;

function emptyDraft(): TrackDraft {
  return {
    fields: {},
    rawMutations: [],
    artworkOp: { op: "keep" },
  };
}

function isDraftEmpty(draft: TrackDraft): boolean {
  return (
    Object.keys(draft.fields).length === 0 &&
    draft.rawMutations.length === 0 &&
    draft.artworkOp.op === "keep"
  );
}

function cloneDrafts(drafts: DraftMap): DraftMap {
  const copy: DraftMap = {};
  for (const [id, d] of Object.entries(drafts)) {
    copy[id] = {
      fields: { ...d.fields },
      rawMutations: d.rawMutations.map((m) => ({ ...m })),
      artworkOp: {
        ...d.artworkOp,
        items: d.artworkOp.items?.map((item) => ({ ...item })),
      },
    };
  }
  return copy;
}

function valuesEqual(
  original: string | number | boolean | null | undefined,
  patch: PatchValue<string | number | boolean>,
): boolean {
  if (patch.action === "keep") return true;
  if (patch.action === "clear") {
    return original === null || original === undefined || original === "";
  }
  if (original === null || original === undefined) return false;
  return original === patch.value;
}

export const useEditorStore = create<EditorStore>()(
  subscribeWithSelector((set, get) => ({
    drafts: {},
    undoStack: [],
    redoStack: [],
    isSaving: false,
    clipboard: null,

    setFieldForTracks: (trackIds, field, patch, tracksById) => {
      const prev = get().drafts;
      const next = cloneDrafts(prev);
      let changedAny = false;

      for (const trackId of trackIds) {
        const track = tracksById.get(trackId);
        if (!track || track.status === "corrupted" || track.status === "unsupported") {
          continue;
        }
        const draft = next[trackId] ?? emptyDraft();
        const origVal = track.metadata[field];

        if (patch.action === "keep" || valuesEqual(origVal, patch)) {
          if (field in draft.fields) {
            delete draft.fields[field];
            changedAny = true;
          }
        } else {
          draft.fields[field] = patch;
          changedAny = true;
        }

        if (isDraftEmpty(draft)) {
          delete next[trackId];
        } else {
          next[trackId] = draft;
        }
      }

      if (!changedAny) return;
      set({
        drafts: next,
        undoStack: [...get().undoStack.slice(-49), prev],
        redoStack: [],
      });
    },

    setBatchFields: (updates, tracksById) => {
      const prev = get().drafts;
      const next = cloneDrafts(prev);
      let changedAny = false;

      for (const { trackId, field, patch } of updates) {
        const track = tracksById.get(trackId);
        if (!track || track.status === "corrupted" || track.status === "unsupported") {
          continue;
        }
        const draft = next[trackId] ?? emptyDraft();
        const origVal = track.metadata[field];
        if (patch.action === "keep" || valuesEqual(origVal, patch)) {
          if (field in draft.fields) {
            delete draft.fields[field];
            changedAny = true;
          }
        } else {
          draft.fields[field] = patch;
          changedAny = true;
        }

        if (isDraftEmpty(draft)) {
          delete next[trackId];
        } else {
          next[trackId] = draft;
        }
      }

      if (!changedAny) return;
      set({
        drafts: next,
        undoStack: [...get().undoStack.slice(-49), prev],
        redoStack: [],
      });
    },

    addRawMutation: (trackId, mutation) => {
      const prev = get().drafts;
      const next = cloneDrafts(prev);
      const draft = next[trackId] ?? emptyDraft();
      draft.rawMutations.push(mutation);
      next[trackId] = draft;
      set({
        drafts: next,
        undoStack: [...get().undoStack.slice(-49), prev],
        redoStack: [],
      });
    },

    setArtworkOp: (trackIds, artworkOp) => {
      const prev = get().drafts;
      const next = cloneDrafts(prev);
      for (const trackId of trackIds) {
        const draft = next[trackId] ?? emptyDraft();
        draft.artworkOp = artworkOp;
        if (isDraftEmpty(draft)) {
          delete next[trackId];
        } else {
          next[trackId] = draft;
        }
      }
      set({
        drafts: next,
        undoStack: [...get().undoStack.slice(-49), prev],
        redoStack: [],
      });
    },

    discardTrackDrafts: (trackIds) => {
      const prev = get().drafts;
      const next = cloneDrafts(prev);
      let changed = false;
      for (const id of trackIds) {
        if (id in next) {
          delete next[id];
          changed = true;
        }
      }
      if (!changed) return;
      set({
        drafts: next,
        undoStack: [...get().undoStack.slice(-49), prev],
        redoStack: [],
      });
    },

    discardAll: () => {
      if (Object.keys(get().drafts).length === 0) return;
      set({
        drafts: {},
        undoStack: [],
        redoStack: [],
      });
    },

    undo: () => {
      const stack = get().undoStack;
      if (stack.length === 0) return;
      const previous = stack[stack.length - 1];
      set({
        drafts: previous,
        undoStack: stack.slice(0, -1),
        redoStack: [...get().redoStack, get().drafts],
      });
    },

    redo: () => {
      const stack = get().redoStack;
      if (stack.length === 0) return;
      const restored = stack[stack.length - 1];
      set({
        drafts: restored,
        redoStack: stack.slice(0, -1),
        undoStack: [...get().undoStack, get().drafts],
      });
    },

    setIsSaving: (isSaving) => set({ isSaving }),
    setClipboard: (clipboard) => set({ clipboard }),

    buildSaveRequests: (tracks) => {
      const drafts = get().drafts;
      const trackMap = new Map(tracks.map((t) => [t.id, t]));
      const requests: SaveTrackRequest[] = [];

      for (const [trackId, draft] of Object.entries(drafts)) {
        if (isDraftEmpty(draft)) continue;
        const track = trackMap.get(trackId);
        if (!track) continue;
        requests.push({
          trackId: track.id,
          path: track.path,
          expectedModifiedMs: track.properties.modifiedAtMs,
          fields: draft.fields,
          rawMutations: draft.rawMutations,
          artworkOp: draft.artworkOp,
        });
      }
      return requests;
    },
  })),
);
