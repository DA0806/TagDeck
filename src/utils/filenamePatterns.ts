import type { UnifiedMetadata } from "@/types/metadata";
import type { KeyNotation } from "@/types/settings";
import { formatKeyInNotation } from "./musicalKey";

const INVALID_WINDOWS_CHARS = /[<>:"/\\|?*]/g;
const WINDOWS_RESERVED_NAMES = new Set([
  "CON",
  "PRN",
  "AUX",
  "NUL",
  "COM1",
  "COM2",
  "COM3",
  "COM4",
  "COM5",
  "COM6",
  "COM7",
  "COM8",
  "COM9",
  "LPT1",
  "LPT2",
  "LPT3",
  "LPT4",
  "LPT5",
  "LPT6",
  "LPT7",
  "LPT8",
  "LPT9",
]);

export const SUPPORTED_PATTERN_TOKENS = [
  "%artist%",
  "%title%",
  "%album%",
  "%albumartist%",
  "%genre%",
  "%year%",
  "%track%",
  "%disc%",
  "%bpm%",
  "%key%",
  "%camelot%",
  "%openkey%",
  "%label%",
  "%mix%",
  "%remixer%",
  "%catalog%",
  "%dummy%",
] as const;

export function sanitizeWindowsFilename(stem: string): string {
  const withoutControls = Array.from(stem)
    .filter((ch) => ch.charCodeAt(0) >= 32)
    .join("");
  let cleaned = withoutControls
    .replace(INVALID_WINDOWS_CHARS, "_")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/[. ]+$/, "");

  if (!cleaned) {
    cleaned = "Untitled";
  }
  if (WINDOWS_RESERVED_NAMES.has(cleaned.toUpperCase())) {
    cleaned = `_${cleaned}`;
  }
  return cleaned;
}

export function renderFilenameFromMetadata(
  pattern: string,
  metadata: UnifiedMetadata,
  fallbackStem: string,
  keyDisplayNotation: KeyNotation = "camelot",
): string {
  const bpmValue =
    metadata.bpm !== null
      ? Number.isInteger(metadata.bpm)
        ? String(metadata.bpm)
        : metadata.bpm.toFixed(2).replace(/\.?0+$/, "")
      : "";

  const replacements: Record<string, string> = {
    "%artist%": metadata.artist ?? "",
    "%title%": metadata.title ?? "",
    "%album%": metadata.album ?? "",
    "%albumartist%": metadata.albumArtist ?? "",
    "%genre%": metadata.genre ?? "",
    "%year%": metadata.year !== null ? String(metadata.year) : "",
    "%track%":
      metadata.trackNumber !== null
        ? String(metadata.trackNumber).padStart(2, "0")
        : "",
    "%disc%":
      metadata.discNumber !== null ? String(metadata.discNumber) : "",
    "%bpm%": bpmValue,
    "%key%": formatKeyInNotation(metadata.musicalKey, keyDisplayNotation),
    "%camelot%": formatKeyInNotation(metadata.musicalKey, "camelot"),
    "%openkey%": formatKeyInNotation(metadata.musicalKey, "openKey"),
    "%label%": metadata.recordLabel ?? "",
    "%mix%": metadata.mixName ?? "",
    "%remixer%": metadata.remixer ?? "",
    "%catalog%": metadata.catalogNumber ?? "",
  };

  let rendered = pattern;
  for (const [token, value] of Object.entries(replacements)) {
    rendered = rendered.split(token).join(value);
  }

  // Clean empty parenthetical/bracket wrappers when optional tokens are missing
  rendered = rendered
    .replace(/\(\s*(?:BPM)?\s*\)/gi, "")
    .replace(/\[\s*\]/g, "")
    .replace(/\s+-\s+$/g, "")
    .replace(/^\s*-\s+/g, "")
    .replace(/\s{2,}/g, " ")
    .trim();

  return sanitizeWindowsFilename(rendered || fallbackStem);
}

function escapeRegex(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

export function parseMetadataFromFilename(
  fileName: string,
  pattern: string,
): Partial<UnifiedMetadata> | null {
  const dotIdx = fileName.lastIndexOf(".");
  const stem = dotIdx > 0 ? fileName.slice(0, dotIdx) : fileName;

  const tokenRegex = /%[a-z]+%/gi;
  const tokens: string[] = [];
  let regexSource = "^";
  let lastIndex = 0;
  let match: RegExpExecArray | null;

  while ((match = tokenRegex.exec(pattern)) !== null) {
    const literal = pattern.slice(lastIndex, match.index);
    regexSource += escapeRegex(literal);

    const token = match[0].toLowerCase();
    tokens.push(token);

    if (token === "%track%" || token === "%disc%" || token === "%year%") {
      regexSource += "(\\d+)";
    } else if (token === "%bpm%") {
      regexSource += "(\\d+(?:[.,]\\d+)?)";
    } else {
      regexSource += "(.+?)";
    }
    lastIndex = match.index + match[0].length;
  }

  regexSource += `${escapeRegex(pattern.slice(lastIndex))}$`;

  const compiled = new RegExp(regexSource, "i");
  const matched = compiled.exec(stem);
  if (!matched) return null;

  const extracted: Partial<UnifiedMetadata> = {};
  tokens.forEach((token, idx) => {
    const rawVal = (matched[idx + 1] ?? "").trim();
    if (!rawVal) return;

    switch (token) {
      case "%artist%":
        extracted.artist = rawVal;
        break;
      case "%title%":
        extracted.title = rawVal;
        break;
      case "%album%":
        extracted.album = rawVal;
        break;
      case "%albumartist%":
        extracted.albumArtist = rawVal;
        break;
      case "%genre%":
        extracted.genre = rawVal;
        break;
      case "%year%": {
        const yr = Number.parseInt(rawVal, 10);
        if (Number.isFinite(yr) && yr >= 1000 && yr <= 9999) {
          extracted.year = yr;
        }
        break;
      }
      case "%track%": {
        const num = Number.parseInt(rawVal, 10);
        if (Number.isFinite(num) && num > 0) extracted.trackNumber = num;
        break;
      }
      case "%disc%": {
        const num = Number.parseInt(rawVal, 10);
        if (Number.isFinite(num) && num > 0) extracted.discNumber = num;
        break;
      }
      case "%bpm%": {
        const parsed = Number.parseFloat(rawVal.replace(",", "."));
        if (Number.isFinite(parsed) && parsed > 0 && parsed < 1000) {
          extracted.bpm = parsed;
        }
        break;
      }
      case "%key%":
      case "%camelot%":
      case "%openkey%":
        extracted.musicalKey = rawVal;
        break;
      case "%label%":
        extracted.recordLabel = rawVal;
        break;
      case "%mix%":
        extracted.mixName = rawVal;
        break;
      case "%remixer%":
        extracted.remixer = rawVal;
        break;
      case "%catalog%":
        extracted.catalogNumber = rawVal;
        break;
      case "%dummy%":
      default:
        break;
    }
  });

  return extracted;
}
