import { describe, expect, it } from "vitest";
import {
  formatKeyInNotation,
  getAllKeyConversions,
  MUSICAL_KEYS,
  parseMusicalKey,
} from "@/utils/musicalKey";

describe("24-key harmonic conversion engine", () => {
  it("contains all 24 unique Camelot and Open Key entries", () => {
    expect(MUSICAL_KEYS).toHaveLength(24);
    expect(new Set(MUSICAL_KEYS.map((k) => k.camelot)).size).toBe(24);
    expect(new Set(MUSICAL_KEYS.map((k) => k.openKey)).size).toBe(24);
  });

  it("matches documented DJ examples accurately", () => {
    expect(getAllKeyConversions("A minor")).toMatchObject({
      recognized: true,
      traditional: "Am",
      camelot: "8A",
      openKey: "1m",
    });
    expect(getAllKeyConversions("C major")).toMatchObject({
      recognized: true,
      traditional: "C",
      camelot: "8B",
      openKey: "1d",
    });
    expect(getAllKeyConversions("Em")).toMatchObject({
      recognized: true,
      traditional: "Em",
      camelot: "9A",
      openKey: "2m",
    });
    expect(getAllKeyConversions("2d")).toMatchObject({
      recognized: true,
      traditional: "G",
      camelot: "9B",
      openKey: "2d",
    });
  });

  it("resolves enharmonic equivalents and zero-padded notations", () => {
    expect(formatKeyInNotation("G#m", "camelot")).toBe("1A");
    expect(formatKeyInNotation("Ab minor", "openKey")).toBe("6m");
    expect(formatKeyInNotation("Gb", "camelot")).toBe("2B");
    expect(formatKeyInNotation("C#", "traditional")).toBe("Db");
    expect(parseMusicalKey("08A")?.openKey).toBe("1m");
    expect(parseMusicalKey("01m")?.traditional).toBe("Am");
  });
});
