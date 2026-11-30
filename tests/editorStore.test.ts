import { beforeEach, describe, expect, it } from "vitest";
import { useEditorStore } from "@/stores/editorStore";
import type { TrackRecord } from "@/types/track";

function makeTrack(id: string, title: string, artist: string): TrackRecord {
  return {
    id,
    path: `C:\\Music\\${id}.mp3`,
    fileName: `${id}.mp3`,
    folderPath: "C:\\Music",
    extension: "mp3",
    status: "ok",
    statusMessage: null,
    isDuplicateInSession: false,
    duplicateGroupId: null,
    isReadOnlyFile: false,
    artworkCount: 0,
    thumbnailDataUrl: null,
    metadata: {
      title,
      artist,
      album: "Same Album",
      albumArtist: null,
      genre: "Techno",
      year: 2025,
      releaseDate: null,
      trackNumber: null,
      totalTracks: null,
      discNumber: null,
      totalDiscs: null,
      subtitle: null,
      comments: null,
      composer: null,
      compilation: null,
      bpm: 130,
      musicalKey: "8A",
      mixName: null,
      trackVersion: null,
      remixer: null,
      recordLabel: null,
      catalogNumber: null,
      energyLevel: null,
      mood: null,
      rating: null,
      grouping: null,
      customDjTags: null,
      trackNotes: null,
      producer: null,
      lyricist: null,
      engineer: null,
      publisher: null,
      copyright: null,
      isrc: null,
      barcode: null,
      originalArtist: null,
      originalAlbum: null,
      originalReleaseDate: null,
      website: null,
      language: null,
      musicbrainzTrackId: null,
      musicbrainzAlbumId: null,
      musicbrainzArtistId: null,
      lyrics: null,
      syncedLyrics: null,
    },
    properties: {
      durationMs: 180000,
      format: "mp3",
      codec: "MPEG",
      bitrateKbps: 320,
      sampleRateHz: 44100,
      bitDepth: null,
      channels: 2,
      fileSizeBytes: 5000000,
      tagVersion: "ID3v2.3",
      id3v2Version: "v2.3",
      modifiedAtMs: 1000,
      hasProtectedDjData: false,
      protectedSummary: [],
    },
    rawTags: [],
  };
}

describe("editorStore draft & undo/redo behavior", () => {
  beforeEach(() => {
    useEditorStore.getState().discardAll();
  });

  it("keeps untouched mixed fields safe and supports explicit clear/replace + undo/redo", () => {
    const t1 = makeTrack("t1", "Alpha", "Artist A");
    const t2 = makeTrack("t2", "Beta", "Artist B");
    const byId = new Map([
      [t1.id, t1],
      [t2.id, t2],
    ]);

    const store = useEditorStore.getState();
    store.setFieldForTracks(
      ["t1", "t2"],
      "genre",
      { action: "set", value: "Melodic Techno" },
      byId,
    );

    const requests = useEditorStore.getState().buildSaveRequests([t1, t2]);
    expect(requests).toHaveLength(2);
    expect(requests[0].fields.genre).toEqual({
      action: "set",
      value: "Melodic Techno",
    });
    // Mixed title was never touched, so it is NOT in fields!
    expect(requests[0].fields.title).toBeUndefined();

    useEditorStore.getState().undo();
    expect(useEditorStore.getState().buildSaveRequests([t1, t2])).toHaveLength(0);

    useEditorStore.getState().redo();
    expect(useEditorStore.getState().buildSaveRequests([t1, t2])).toHaveLength(2);
  });
});
