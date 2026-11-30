import type { KeyNotation } from "@/types/settings";

export interface MusicalKeyEntry {
  camelot: string;
  openKey: string;
  traditional: string;
  traditionalLong: string;
  aliases: string[];
  /** Subtle RGBA pill styling tuned for high legibility in both dark & light themes */
  hue: number;
}

export const MUSICAL_KEYS: readonly MusicalKeyEntry[] = [
  { camelot: "1A", openKey: "6m", traditional: "Abm", traditionalLong: "Ab minor", aliases: ["abm", "g#m", "ab minor", "g# minor", "abmin", "g#min", "ab-minor", "g#-minor"], hue: 195 },
  { camelot: "1B", openKey: "6d", traditional: "B", traditionalLong: "B major", aliases: ["b", "bmaj", "b major", "cb", "cbmaj", "cb major", "b-major"], hue: 195 },
  { camelot: "2A", openKey: "7m", traditional: "Ebm", traditionalLong: "Eb minor", aliases: ["ebm", "d#m", "eb minor", "d# minor", "ebmin", "d#min"], hue: 215 },
  { camelot: "2B", openKey: "7d", traditional: "F#", traditionalLong: "F# major", aliases: ["f#", "gb", "f#maj", "gbmaj", "f# major", "gb major"], hue: 215 },
  { camelot: "3A", openKey: "8m", traditional: "Bbm", traditionalLong: "Bb minor", aliases: ["bbm", "a#m", "bb minor", "a# minor", "bbmin", "a#min"], hue: 245 },
  { camelot: "3B", openKey: "8d", traditional: "Db", traditionalLong: "Db major", aliases: ["db", "c#", "dbmaj", "c#maj", "db major", "c# major"], hue: 245 },
  { camelot: "4A", openKey: "9m", traditional: "Fm", traditionalLong: "F minor", aliases: ["fm", "f minor", "fmin", "f-minor", "e#m"], hue: 272 },
  { camelot: "4B", openKey: "9d", traditional: "Ab", traditionalLong: "Ab major", aliases: ["ab", "g#", "abmaj", "g#maj", "ab major", "g# major"], hue: 272 },
  { camelot: "5A", openKey: "10m", traditional: "Cm", traditionalLong: "C minor", aliases: ["cm", "c minor", "cmin", "c-minor"], hue: 300 },
  { camelot: "5B", openKey: "10d", traditional: "Eb", traditionalLong: "Eb major", aliases: ["eb", "d#", "ebmaj", "d#maj", "eb major", "d# major"], hue: 300 },
  { camelot: "6A", openKey: "11m", traditional: "Gm", traditionalLong: "G minor", aliases: ["gm", "g minor", "gmin", "g-minor"], hue: 332 },
  { camelot: "6B", openKey: "11d", traditional: "Bb", traditionalLong: "Bb major", aliases: ["bb", "a#", "bbmaj", "a#maj", "bb major", "a# major"], hue: 332 },
  { camelot: "7A", openKey: "12m", traditional: "Dm", traditionalLong: "D minor", aliases: ["dm", "d minor", "dmin", "d-minor"], hue: 8 },
  { camelot: "7B", openKey: "12d", traditional: "F", traditionalLong: "F major", aliases: ["f", "fmaj", "f major", "f-major", "e#"], hue: 8 },
  { camelot: "8A", openKey: "1m", traditional: "Am", traditionalLong: "A minor", aliases: ["am", "a minor", "amin", "a-minor"], hue: 28 },
  { camelot: "8B", openKey: "1d", traditional: "C", traditionalLong: "C major", aliases: ["c", "cmaj", "c major", "c-major"], hue: 28 },
  { camelot: "9A", openKey: "2m", traditional: "Em", traditionalLong: "E minor", aliases: ["em", "e minor", "emin", "e-minor", "fbm"], hue: 46 },
  { camelot: "9B", openKey: "2d", traditional: "G", traditionalLong: "G major", aliases: ["g", "gmaj", "g major", "g-major"], hue: 46 },
  { camelot: "10A", openKey: "3m", traditional: "Bm", traditionalLong: "B minor", aliases: ["bm", "b minor", "bmin", "b-minor", "cbm"], hue: 84 },
  { camelot: "10B", openKey: "3d", traditional: "D", traditionalLong: "D major", aliases: ["d", "dmaj", "d major", "d-major"], hue: 84 },
  { camelot: "11A", openKey: "4m", traditional: "F#m", traditionalLong: "F# minor", aliases: ["f#m", "gbm", "f# minor", "gb minor", "f#min", "gbmin"], hue: 142 },
  { camelot: "11B", openKey: "4d", traditional: "A", traditionalLong: "A major", aliases: ["a", "amaj", "a major", "a-major"], hue: 142 },
  { camelot: "12A", openKey: "5m", traditional: "C#m", traditionalLong: "C# minor", aliases: ["c#m", "dbm", "c# minor", "db minor", "c#min", "dbmin"], hue: 170 },
  { camelot: "12B", openKey: "5d", traditional: "E", traditionalLong: "E major", aliases: ["e", "emaj", "e major", "e-major", "fb"], hue: 170 },
] as const;

const LOOKUP_MAP = new Map<string, MusicalKeyEntry>();

function normalizeKeyToken(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replaceAll("♯", "#")
    .replaceAll("♭", "b")
    .replace(/\s+/g, " ");
}

for (const entry of MUSICAL_KEYS) {
  LOOKUP_MAP.set(entry.camelot.toLowerCase(), entry);
  LOOKUP_MAP.set(entry.camelot.toLowerCase().padStart(3, "0"), entry);
  LOOKUP_MAP.set(entry.openKey.toLowerCase(), entry);
  LOOKUP_MAP.set(entry.openKey.toLowerCase().padStart(3, "0"), entry);
  LOOKUP_MAP.set(entry.traditional.toLowerCase(), entry);
  LOOKUP_MAP.set(entry.traditionalLong.toLowerCase(), entry);
  for (const alias of entry.aliases) {
    LOOKUP_MAP.set(alias, entry);
  }
}

export function parseMusicalKey(raw: string | null | undefined): MusicalKeyEntry | null {
  if (!raw) return null;
  const normalized = normalizeKeyToken(raw);
  if (!normalized) return null;

  const direct = LOOKUP_MAP.get(normalized);
  if (direct) return direct;

  // Strip leading zero for Camelot/OpenKey like 08A or 01m
  const stripped = normalized.replace(/^0([1-9][abmd])$/, "$1");
  return LOOKUP_MAP.get(stripped) ?? null;
}

export function formatKeyInNotation(
  raw: string | null | undefined,
  notation: KeyNotation,
): string {
  if (!raw) return "";
  const parsed = parseMusicalKey(raw);
  if (!parsed) return raw.trim();
  switch (notation) {
    case "camelot":
      return parsed.camelot;
    case "openKey":
      return parsed.openKey;
    case "traditional":
      return parsed.traditional;
  }
}

export function getAllKeyConversions(raw: string | null | undefined): {
  recognized: boolean;
  traditional: string;
  camelot: string;
  openKey: string;
  hue: number | null;
} {
  const parsed = parseMusicalKey(raw);
  if (!parsed) {
    return {
      recognized: false,
      traditional: raw?.trim() ?? "",
      camelot: "",
      openKey: "",
      hue: null,
    };
  }
  return {
    recognized: true,
    traditional: parsed.traditional,
    camelot: parsed.camelot,
    openKey: parsed.openKey,
    hue: parsed.hue,
  };
}

export function getCamelotBadgeStyle(raw: string | null | undefined): {
  backgroundColor: string;
  borderColor: string;
  color: string;
} | null {
  const parsed = parseMusicalKey(raw);
  if (!parsed) return null;
  return {
    backgroundColor: `hsla(${parsed.hue}, 72%, 52%, 0.14)`,
    borderColor: `hsla(${parsed.hue}, 72%, 52%, 0.34)`,
    color: `hsl(${parsed.hue}, 78%, 68%)`,
  };
}
