import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";

import { App } from "@/App";
import { InspectorPanel } from "@/features/metadata/InspectorPanel";
import { BatchToolsModal } from "@/features/batch-edit/BatchToolsModal";
import { SettingsModal } from "@/features/settings/SettingsModal";
import { TooltipProvider } from "@/components/ui/primitives";
import { DEFAULT_SETTINGS, useSettingsStore } from "@/stores/settingsStore";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import type { TrackRecord } from "@/types/track";

vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => false,
  invoke: vi.fn(async (cmd: string) => {
    if (cmd === "get_settings") return { ...DEFAULT_SETTINGS, language: "en" };
    if (cmd === "get_capabilities_matrix") return { formats: {} };
    if (cmd === "list_backups") return [];
    if (cmd === "player_status") {
      return {
        trackId: null,
        path: null,
        isPlaying: false,
        positionMs: 0,
        durationMs: 0,
        volume: 0.85,
        muted: false,
        mode: "none",
        error: null,
      };
    }
    return null;
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: vi.fn(async () => () => {}),
  }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
  save: vi.fn(async () => null),
}));

beforeAll(() => {
  class MockResizeObserver {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("ResizeObserver", MockResizeObserver);

  class MockPath2D {
    moveTo() {}
    lineTo() {}
    closePath() {}
  }
  vi.stubGlobal("Path2D", MockPath2D);

  Object.defineProperty(HTMLCanvasElement.prototype, "getContext", {
    configurable: true,
    value: vi.fn(() => ({
      clearRect: vi.fn(),
      fillRect: vi.fn(),
      rect: vi.fn(),
      roundRect: vi.fn(),
      clip: vi.fn(),
      save: vi.fn(),
      restore: vi.fn(),
      drawImage: vi.fn(),
      setTransform: vi.fn(),
      setLineDash: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      stroke: vi.fn(),
      fill: vi.fn(),
      measureText: vi.fn(() => ({ width: 32 })),
      fillText: vi.fn(),
      scale: vi.fn(),
      fillStyle: "",
      strokeStyle: "",
      globalAlpha: 1,
      globalCompositeOperation: "source-over",
      lineWidth: 1,
      font: "",
      textAlign: "left",
      textBaseline: "alphabetic",
    })),
  });
});

function makeFixtureTrack(id = "track-1"): TrackRecord {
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
      title: "Club Peak",
      artist: "DJ Test",
      album: "Warehouse Sessions",
      albumArtist: null,
      genre: "Techno",
      year: 2025,
      releaseDate: "2025-05-01",
      trackNumber: 1,
      totalTracks: 10,
      discNumber: 1,
      totalDiscs: 1,
      subtitle: null,
      comments: "Peak hour tool",
      composer: null,
      compilation: false,
      bpm: 132,
      musicalKey: "8A",
      mixName: "Extended Mix",
      trackVersion: null,
      remixer: null,
      recordLabel: "TagDeck Records",
      catalogNumber: "TD-001",
      energyLevel: 8,
      mood: "Driving",
      rating: 5,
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
      durationMs: 365000,
      format: "mp3",
      codec: "MP3",
      bitrateKbps: 320,
      sampleRateHz: 44100,
      bitDepth: null,
      channels: 2,
      fileSizeBytes: 14_600_000,
      tagVersion: "ID3v2.3",
      id3v2Version: "v2.3",
      modifiedAtMs: 1_700_000_000_000,
      hasProtectedDjData: true,
      protectedSummary: ["Serato GEOB (Markers2)"],
    },
    rawTags: [],
  };
}

describe("TagDeck UI integration", () => {
  beforeEach(() => {
    useSettingsStore.setState({
      settings: { ...DEFAULT_SETTINGS, language: "en", theme: "dark" },
      loaded: true,
      capabilities: null,
    });
    useLibraryStore.getState().clearTracks();
    useEditorStore.getState().discardAll();
  });

  it("renders App shell with TopCommandBar and empty dropzone", async () => {
    await act(async () => {
      render(<App />);
    });
    expect(screen.getByText("TagDeck")).toBeInTheDocument();
    expect(screen.getAllByText("Add Files").length).toBeGreaterThanOrEqual(2);
    expect(screen.getAllByText("Add Folder").length).toBeGreaterThanOrEqual(2);
    expect(screen.getByText("Batch Tools")).toBeInTheDocument();
    expect(
      screen.getByText("Drop your tracks or folders here"),
    ).toBeInTheDocument();
  });

  it("renders InspectorPanel with selected track and tracks unsaved draft edits", () => {
    const track = makeFixtureTrack();
    useLibraryStore.getState().addTracks([track]);
    useLibraryStore.getState().selectOne(track.id);

    render(
      <TooltipProvider>
        <InspectorPanel />
      </TooltipProvider>,
    );

    expect(screen.getByText("Club Peak")).toBeInTheDocument();
    expect(screen.getByText("Basic")).toBeInTheDocument();
    expect(screen.getByText("DJ")).toBeInTheDocument();
    expect(screen.getByText("Raw Tags")).toBeInTheDocument();

    const titleInput = screen.getByDisplayValue("Club Peak");
    fireEvent.change(titleInput, { target: { value: "Club Peak (VIP)" } });

    expect(Object.keys(useEditorStore.getState().drafts)).toEqual([track.id]);
  });

  it("renders SettingsModal and BatchToolsModal cleanly when opened", () => {
    const track = makeFixtureTrack();
    useLibraryStore.getState().addTracks([track]);
    useLibraryStore.getState().selectOne(track.id);

    const { unmount } = render(
      <TooltipProvider>
        <SettingsModal open={true} onOpenChange={() => {}} />
      </TooltipProvider>,
    );
    expect(screen.getByText("Preferences")).toBeInTheDocument();
    unmount();

    render(
      <TooltipProvider>
        <BatchToolsModal open={true} onOpenChange={() => {}} />
      </TooltipProvider>,
    );
    expect(screen.getByText(/Batch Tools/)).toBeInTheDocument();
    expect(screen.getByText("Filename → Tags")).toBeInTheDocument();
  });
});
