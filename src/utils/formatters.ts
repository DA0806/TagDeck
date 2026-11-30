export function formatDurationMs(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "0:00";
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return idx === 0 ? `${value} B` : `${value.toFixed(value >= 10 ? 1 : 2)} ${units[idx]}`;
}

export function formatSampleRate(hz: number | null): string {
  if (!hz) return "—";
  return `${(hz / 1000).toFixed(hz % 1000 === 0 ? 0 : 1)} kHz`;
}

export function formatBpm(bpm: number | null): string {
  if (bpm === null || !Number.isFinite(bpm)) return "—";
  return Number.isInteger(bpm) ? String(bpm) : bpm.toFixed(2).replace(/\.?0+$/, "");
}

export function transformCase(value: string, mode: "title" | "upper" | "lower" | "sentence"): string {
  switch (mode) {
    case "upper":
      return value.toUpperCase();
    case "lower":
      return value.toLowerCase();
    case "sentence": {
      const trimmed = value.trim().toLowerCase();
      if (!trimmed) return "";
      return trimmed.charAt(0).toUpperCase() + trimmed.slice(1);
    }
    case "title": {
      const minorWords = new Set(["a", "an", "and", "as", "at", "but", "by", "for", "in", "nor", "of", "on", "or", "per", "the", "to", "vs", "feat", "ft"]);
      const words = value.trim().split(/\s+/);
      return words
        .map((word, index) => {
          if (!word) return word;
          const lower = word.toLowerCase();
          if (index > 0 && index < words.length - 1 && minorWords.has(lower)) {
            return lower;
          }
          // Preserve parenthetical/bracket prefixes like "(Remix)"
          const match = /^([([{]*)(.*)$/.exec(lower);
          if (!match) return lower;
          const [, prefix, rest] = match;
          if (!rest) return prefix;
          return prefix + rest.charAt(0).toUpperCase() + rest.slice(1);
        })
        .join(" ");
    }
  }
}
