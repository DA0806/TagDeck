/*
 * Portions derived from Tidal-Extractor
 * Copyright (c) 2026 Felipe Andrés Cañas Flamenco
 * Licensed under the MIT License (see docs/THIRD_PARTY_LICENSES.md).
 */

import { getBandRenderSpecs, WAVEFORM_PALETTES, type BandRenderSpec } from "./palettes";
import { resampleWaveformBands } from "./resampling";
import { clampFraction, formatHoverTimestamp } from "./timeline";
import type { WaveformBands, WaveformMode, WaveformPalette } from "./types";

const SILENCE_CORE_THRESHOLD = 0.002;

export interface RenderWaveformOptions {
  width: number;
  height: number;
  bands: WaveformBands;
  totalBins?: number;
  analyzedBins?: number;
  progress: number;
  hoverFraction: number | null;
  durationMs: number;
  mode: WaveformMode;
  palette?: WaveformPalette;
  staticCache?: WaveformStaticCache | null;
  cacheKey?: string;
  dpr?: number;
}

function buildBandEnvelopePath(
  data: readonly number[],
  coveredWidth: number,
  centerY: number,
  halfHeightScale: number,
  bandScale: number,
  minHeight: number,
): Path2D | null {
  const n = data.length;
  if (n === 0 || coveredWidth <= 0) return null;

  const p = new Path2D();
  const effScale = halfHeightScale * bandScale;
  const maxIdx = n - 1;
  const xForIndex = (idx: number): number =>
    maxIdx === 0 ? coveredWidth : (idx / maxIdx) * coveredWidth;

  p.moveTo(0, centerY);
  for (let i = 0; i < n; i++) {
    const raw = data[i];
    const amp = raw > SILENCE_CORE_THRESHOLD ? Math.max(minHeight, raw * effScale) : 0;
    p.lineTo(xForIndex(i), centerY - amp);
  }
  p.lineTo(coveredWidth, centerY);
  for (let i = maxIdx; i >= 0; i--) {
    const raw = data[i];
    const amp = raw > SILENCE_CORE_THRESHOLD ? Math.max(minHeight, raw * effScale) : 0;
    p.lineTo(xForIndex(i), centerY + amp);
  }
  p.closePath();
  return p;
}

function drawBandLayer(
  ctx: CanvasRenderingContext2D,
  bands: WaveformBands,
  specs: BandRenderSpec[],
  coveredWidth: number,
  height: number,
  isDimPass: boolean,
  mode: WaveformMode,
) {
  const centerY = height / 2;
  const halfHeightScale = (height / 2) * 0.9;

  for (const spec of specs) {
    const data = bands[spec.key];
    if (!data || data.length === 0) continue;

    ctx.globalAlpha = isDimPass ? (mode === "rgb" ? 0.2 : 0.28) : spec.alpha;
    ctx.globalCompositeOperation = isDimPass
      ? mode === "rgb"
        ? "lighter"
        : "source-over"
      : spec.blend;

    const path = buildBandEnvelopePath(
      data,
      coveredWidth,
      centerY,
      halfHeightScale,
      spec.scale,
      spec.minHeight,
    );
    if (!path) continue;
    ctx.fillStyle = spec.color;
    ctx.fill(path);
  }

  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "source-over";
}

/**
 * Two-layer offscreen cache storing pre-rendered dimmed & bright static waveform canvases
 * so 60fps playhead/hover updates only need a fast blit + clip rather than rebuilding Path2D every frame.
 */
export class WaveformStaticCache {
  private dimCanvas: HTMLCanvasElement | null = null;
  private brightCanvas: HTMLCanvasElement | null = null;
  private lastKey = "";
  private lastWidth = 0;
  private lastHeight = 0;
  private lastDpr = 1;
  private lastMode: WaveformMode = "3band";
  private lastBandsRef: WaveformBands | null = null;
  private lastCoveredWidth = 0;

  ensureRendered(
    width: number,
    height: number,
    dpr: number,
    bands: WaveformBands,
    coveredWidth: number,
    mode: WaveformMode,
    palette: WaveformPalette,
    cacheKey: string,
  ): { dimCanvas: HTMLCanvasElement; brightCanvas: HTMLCanvasElement } | null {
    if (typeof document === "undefined") return null;

    const physW = Math.max(1, Math.round(width * dpr));
    const physH = Math.max(1, Math.round(height * dpr));

    const hit =
      this.dimCanvas &&
      this.brightCanvas &&
      this.lastKey === cacheKey &&
      this.lastWidth === width &&
      this.lastHeight === height &&
      this.lastDpr === dpr &&
      this.lastMode === mode &&
      this.lastBandsRef === bands &&
      Math.abs(this.lastCoveredWidth - coveredWidth) < 0.25;

    if (hit && this.dimCanvas && this.brightCanvas) {
      return { dimCanvas: this.dimCanvas, brightCanvas: this.brightCanvas };
    }

    if (!this.dimCanvas) this.dimCanvas = document.createElement("canvas");
    if (!this.brightCanvas) this.brightCanvas = document.createElement("canvas");

    const specs = getBandRenderSpecs(mode, palette);
    const targetCols = Math.max(1, Math.round(coveredWidth));
    const displayBands = resampleWaveformBands(bands, targetCols);

    for (const [layerCanvas, isDim] of [
      [this.dimCanvas, true],
      [this.brightCanvas, false],
    ] as const) {
      layerCanvas.width = physW;
      layerCanvas.height = physH;
      const lctx = layerCanvas.getContext("2d");
      if (!lctx) return null;
      lctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      lctx.clearRect(0, 0, width, height);
      lctx.fillStyle = "#000000";
      lctx.fillRect(0, 0, width, height);
      drawBandLayer(lctx, displayBands, specs, coveredWidth, height, isDim, mode);
    }

    this.lastKey = cacheKey;
    this.lastWidth = width;
    this.lastHeight = height;
    this.lastDpr = dpr;
    this.lastMode = mode;
    this.lastBandsRef = bands;
    this.lastCoveredWidth = coveredWidth;

    return { dimCanvas: this.dimCanvas, brightCanvas: this.brightCanvas };
  }

  invalidate(): void {
    this.lastKey = "";
    this.lastBandsRef = null;
  }
}

export function renderClubWaveformFrame(
  ctx: CanvasRenderingContext2D,
  options: RenderWaveformOptions,
): void {
  const {
    width: w,
    height: h,
    bands,
    totalBins,
    analyzedBins,
    progress,
    hoverFraction,
    durationMs,
    mode,
    palette = WAVEFORM_PALETTES[mode] ?? WAVEFORM_PALETTES["3band"],
    staticCache,
    cacheKey = "",
    dpr = 1,
  } = options;

  if (w <= 0 || h <= 0) return;

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#000000";
  ctx.fillRect(0, 0, w, h);

  const count = bands.low.length;
  if (count === 0) return;

  const effectiveTotalBins = Math.max(count, totalBins ?? count);
  const effectiveAnalyzed = Math.min(effectiveTotalBins, analyzedBins ?? count);
  const coverageRatio =
    effectiveTotalBins > 0 ? clampFraction(effectiveAnalyzed / effectiveTotalBins) : 1;
  const coveredWidth = coverageRatio * w;

  const clampedProgress = clampFraction(progress);
  const playheadX = clampedProgress * w;
  const playedCoveredWidth = Math.min(playheadX, coveredWidth);

  const cached = staticCache?.ensureRendered(
    w,
    h,
    dpr,
    bands,
    coveredWidth,
    mode,
    palette,
    cacheKey,
  );

  if (cached) {
    ctx.drawImage(cached.dimCanvas, 0, 0, w, h);
    if (playedCoveredWidth > 0.5) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, 0, playedCoveredWidth, h);
      ctx.clip();
      ctx.drawImage(cached.brightCanvas, 0, 0, w, h);
      ctx.restore();
    }
  } else {
    // Direct draw fallback (e.g. headless unit tests with mocked 2D context)
    const specs = getBandRenderSpecs(mode, palette);
    const displayBands = resampleWaveformBands(bands, Math.max(1, Math.round(coveredWidth)));
    drawBandLayer(ctx, displayBands, specs, coveredWidth, h, true, mode);
    if (playedCoveredWidth > 0.5) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, 0, playedCoveredWidth, h);
      ctx.clip();
      drawBandLayer(ctx, displayBands, specs, coveredWidth, h, false, mode);
      ctx.restore();
    }
  }

  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "source-over";

  // Playhead line
  ctx.strokeStyle = "#ffffff";
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.moveTo(playheadX, 0);
  ctx.lineTo(playheadX, h);
  ctx.stroke();

  // Hover region highlight, dashed guide, and timestamp pill
  if (hoverFraction !== null && durationMs > 0) {
    const clampedHover = clampFraction(hoverFraction);
    const hx = clampedHover * w;
    const left = Math.min(playheadX, hx);
    const right = Math.max(playheadX, hx);

    if (Math.abs(hx - playheadX) > 2) {
      ctx.fillStyle = "rgba(255,255,255,0.06)";
      ctx.fillRect(left, 0, right - left, h);
    }

    ctx.strokeStyle = "rgba(255,255,255,0.25)";
    ctx.lineWidth = 1;
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(hx, 0);
    ctx.lineTo(hx, h);
    ctx.stroke();
    ctx.setLineDash([]);

    const hoverMs = clampedHover * durationMs;
    const label = formatHoverTimestamp(hoverMs);

    ctx.font = '11px "JetBrains Mono Variable", "JetBrains Mono", monospace';
    const textW = ctx.measureText(label).width + 8;
    const textH = 18;
    const tx = Math.max(2, Math.min(hx - textW / 2, w - textW - 2));
    const ty = 2;

    ctx.fillStyle = "rgba(0,0,0,0.85)";
    ctx.strokeStyle = "rgba(255,255,255,0.15)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    if (typeof ctx.roundRect === "function") {
      ctx.roundRect(tx, ty, textW, textH, 4);
    } else {
      ctx.rect(tx, ty, textW, textH);
    }
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = "#ffffff";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, tx + textW / 2, ty + textH / 2);
  }
}
