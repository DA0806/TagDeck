import type { WaveformBands } from "./types";

/**
 * Peak-preserving band resampling to match a target display column count.
 * Preserves sharp transients when downsampling and interpolates smoothly when upsampling.
 */
export function resampleBand(
  source: readonly number[],
  targetColumns: number,
): number[] {
  const n = source.length;
  const cols = Math.max(0, Math.floor(targetColumns));
  if (n === 0 || cols === 0) return [];
  if (n === cols) return source.slice();

  const out = new Array<number>(cols);

  if (n > cols) {
    for (let x = 0; x < cols; x++) {
      const start = Math.floor((x * n) / cols);
      const end = Math.max(start + 1, Math.floor(((x + 1) * n) / cols));
      let maxVal = 0;
      for (let i = start; i < end && i < n; i++) {
        const v = source[i];
        if (v > maxVal) maxVal = v;
      }
      out[x] = maxVal;
    }
    return out;
  }

  // Upsampling (linear interpolation across endpoint-aligned coordinates)
  if (cols === 1) {
    out[0] = source[0];
    return out;
  }
  const maxSrcIdx = n - 1;
  const maxColIdx = cols - 1;
  for (let x = 0; x < cols; x++) {
    const pos = (x / maxColIdx) * maxSrcIdx;
    const lo = Math.floor(pos);
    const hi = Math.min(maxSrcIdx, lo + 1);
    const frac = pos - lo;
    out[x] = source[lo] * (1 - frac) + source[hi] * frac;
  }
  return out;
}

export function resampleWaveformBands(
  bands: WaveformBands,
  targetColumns: number,
): WaveformBands {
  return {
    low: resampleBand(bands.low, targetColumns),
    mid: resampleBand(bands.mid, targetColumns),
    high: resampleBand(bands.high, targetColumns),
  };
}
