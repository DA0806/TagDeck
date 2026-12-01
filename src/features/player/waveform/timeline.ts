/**
 * Pure timeline conversion utilities connecting pixels, normalized fractions,
 * milliseconds, and bin indices without rounding drift.
 */

export function clampFraction(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.max(0, Math.min(1, value));
}

export function reconcileWaveformDurationMs(
  waveformDurationMs: number | undefined,
  playbackDurationMs: number | undefined,
  metadataDurationMs: number | undefined,
): number {
  if (playbackDurationMs && playbackDurationMs > 0) return playbackDurationMs;
  if (waveformDurationMs && waveformDurationMs > 0) return waveformDurationMs;
  if (metadataDurationMs && metadataDurationMs > 0) return metadataDurationMs;
  return 0;
}

export function pointerXToFraction(
  clientX: number,
  rectLeft: number,
  rectWidth: number,
): number {
  if (rectWidth <= 0) return 0;
  return clampFraction((clientX - rectLeft) / rectWidth);
}

export function fractionToPositionMs(
  fraction: number,
  durationMs: number,
): number {
  if (!Number.isFinite(durationMs) || durationMs <= 0) return 0;
  return Math.round(clampFraction(fraction) * durationMs);
}

export function positionMsToFraction(
  positionMs: number,
  durationMs: number,
): number {
  if (!Number.isFinite(durationMs) || durationMs <= 0) return 0;
  return clampFraction(positionMs / durationMs);
}

export function fractionToBinIndex(
  fraction: number,
  totalBins: number,
): number {
  if (totalBins <= 1) return 0;
  return Math.round(clampFraction(fraction) * (totalBins - 1));
}

export function formatHoverTimestamp(positionMs: number): string {
  const totalSeconds = Math.max(0, Math.floor(positionMs / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;

  if (hours > 0) {
    return `${hours}:${minutes.toString().padStart(2, "0")}:${seconds
      .toString()
      .padStart(2, "0")}`;
  }
  return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}
