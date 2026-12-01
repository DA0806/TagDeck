/*
 * Portions derived from Tidal-Extractor
 * Copyright (c) 2026 Felipe Andrés Cañas Flamenco
 * Licensed under the MIT License (see docs/THIRD_PARTY_LICENSES.md).
 */

import type { WaveformMode, WaveformPalette } from "./types";

export const WAVEFORM_PALETTES: Record<WaveformMode, WaveformPalette> = {
  "3band": {
    low: "#0054e2",
    mid: "#b3680a",
    high: "#f6ebd8",
  },
  rgb: {
    low: "#ff0844",
    mid: "#00e676",
    high: "#00b0ff",
  },
};

export interface BandRenderSpec {
  key: "low" | "mid" | "high";
  color: string;
  scale: number;
  minHeight: number;
  alpha: number;
  blend: GlobalCompositeOperation;
}

export function getBandRenderSpecs(
  mode: WaveformMode,
  palette: WaveformPalette = WAVEFORM_PALETTES[mode] ?? WAVEFORM_PALETTES["3band"],
): BandRenderSpec[] {
  if (mode === "rgb") {
    return [
      { key: "low", color: palette.low, scale: 1.0, minHeight: 0, alpha: 0.88, blend: "source-over" },
      { key: "mid", color: palette.mid, scale: 0.85, minHeight: 0, alpha: 0.78, blend: "lighter" },
      { key: "high", color: palette.high, scale: 0.9, minHeight: 0, alpha: 0.82, blend: "lighter" },
    ];
  }

  // Genuine Rekordbox 3Band layering:
  // - Low (#0054e2): wide bass foundation (scale 1.0)
  // - Mid (#b3680a): musical mid core (scale 0.68)
  // - High (#f6ebd8): sharp transient spikes & thin core on active audio (scale 0.85, min 1.5px)
  return [
    { key: "low", color: palette.low, scale: 1.0, minHeight: 0, alpha: 1.0, blend: "source-over" },
    { key: "mid", color: palette.mid, scale: 0.68, minHeight: 0, alpha: 1.0, blend: "source-over" },
    { key: "high", color: palette.high, scale: 0.85, minHeight: 1.5, alpha: 1.0, blend: "source-over" },
  ];
}
