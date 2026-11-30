import { describe, expect, it } from "vitest";
import {
  parseMetadataFromFilename,
  renderFilenameFromMetadata,
  sanitizeWindowsFilename,
} from "@/utils/filenamePatterns";
import type { UnifiedMetadata } from "@/types/metadata";

const baseMeta: UnifiedMetadata = {
  title: "Midnight Groove",
  artist: "DJ Nova",
  album: "Club Cuts",
  albumArtist: null,
  genre: "Tech House",
  year: 2026,
  releaseDate: null,
  trackNumber: 3,
  totalTracks: null,
  discNumber: null,
  totalDiscs: null,
  subtitle: null,
  comments: null,
  composer: null,
  compilation: null,
  bpm: 128.5,
  musicalKey: "Am",
  mixName: "Extended Mix",
  trackVersion: null,
  remixer: null,
  recordLabel: "Obsidian Records",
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
};

describe("filename pattern rendering and parsing", () => {
  it("renders DJ filename patterns cleanly", () => {
    expect(
      renderFilenameFromMetadata("%artist% - %title%", baseMeta, "fallback"),
    ).toBe("DJ Nova - Midnight Groove");

    expect(
      renderFilenameFromMetadata(
        "%artist% - %title% (%bpm% BPM)",
        baseMeta,
        "fallback",
      ),
    ).toBe("DJ Nova - Midnight Groove (128.5 BPM)");

    expect(
      renderFilenameFromMetadata(
        "%artist% - %title% [%camelot%]",
        baseMeta,
        "fallback",
      ),
    ).toBe("DJ Nova - Midnight Groove [8A]");
  });

  it("sanitizes Windows reserved names and forbidden characters", () => {
    expect(sanitizeWindowsFilename('Track: "One" / <Two>?*')).toBe(
      "Track_ _One_ _ _Two___",
    );
    expect(sanitizeWindowsFilename("CON")).toBe("_CON");
  });

  it("parses metadata tokens from filenames", () => {
    const parsed = parseMetadataFromFilename(
      "04. Solomun - After Rain (124.5 BPM) [9A].flac",
      "%track%. %artist% - %title% (%bpm% BPM) [%camelot%]",
    );
    expect(parsed).toEqual({
      trackNumber: 4,
      artist: "Solomun",
      title: "After Rain",
      bpm: 124.5,
      musicalKey: "9A",
    });
  });
});
