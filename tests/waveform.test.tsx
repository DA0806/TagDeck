import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";

import { WaveformCanvas } from "@/features/player/WaveformCanvas";
import { getBandRenderSpecs, WAVEFORM_PALETTES } from "@/features/player/waveform/palettes";
import { resampleBand, resampleWaveformBands } from "@/features/player/waveform/resampling";
import {
  clampFraction,
  formatHoverTimestamp,
  fractionToBinIndex,
  fractionToPositionMs,
  pointerXToFraction,
  positionMsToFraction,
  reconcileWaveformDurationMs,
} from "@/features/player/waveform/timeline";
import type { WaveformData } from "@/features/player/waveform/types";
import { usePlayerStore } from "@/stores/playerStore";

const mockCtx = {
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
};

beforeAll(() => {
  if (typeof globalThis.PointerEvent === "undefined") {
    class PolyfillPointerEvent extends MouseEvent {
      pointerId: number;
      constructor(type: string, params: PointerEventInit = {}) {
        super(type, params);
        this.pointerId = params.pointerId ?? 1;
      }
    }
    vi.stubGlobal("PointerEvent", PolyfillPointerEvent);
  }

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
    value: vi.fn(() => mockCtx),
  });
});

function makeWaveformFixture(trackId = "track-1"): WaveformData {
  const n = 120;
  const low = Array.from({ length: n }, (_, i) => (i >= 40 && i <= 80 ? 0.85 : 0.15));
  const mid = Array.from({ length: n }, (_, i) => (i >= 20 && i <= 60 ? 0.65 : 0.1));
  const high = Array.from({ length: n }, (_, i) => (i % 10 === 0 ? 0.9 : 0.12));

  return {
    trackId,
    durationMs: 245_000,
    sampleRate: 44_100,
    channels: 2,
    samplesPerBin: 90_000,
    totalBins: n,
    analyzedBins: n,
    totalFramesDecoded: 10_804_500,
    complete: true,
    algorithmVersion: "td-club-sos-v1",
    bands: { low, mid, high },
    rawBands: { low, mid, high },
    normalizationFactors: { low: 1.0, mid: 1.0, high: 1.0 },
    bandPeaks: { low: 0.85, mid: 0.65, high: 0.9 },
    bandRmsSummary: { low: 0.4, mid: 0.3, high: 0.25 },
    binMetrics: {
      minAmplitude: Array.from({ length: n }, () => -0.5),
      maxAmplitude: Array.from({ length: n }, () => 0.5),
      absPeak: Array.from({ length: n }, () => 0.5),
      trueRms: Array.from({ length: n }, () => 0.25),
      sampleCount: Array.from({ length: n }, () => 90_000),
    },
  };
}

describe("waveform utilities & Rekordbox palettes", () => {
  it("converts fractions, pixels, timestamps, and durations cleanly", () => {
    expect(clampFraction(-0.5)).toBe(0);
    expect(clampFraction(1.4)).toBe(1);
    expect(clampFraction(Number.NaN)).toBe(0);

    expect(pointerXToFraction(150, 50, 200)).toBeCloseTo(0.5);
    expect(pointerXToFraction(0, 50, 200)).toBe(0);
    expect(pointerXToFraction(500, 50, 200)).toBe(1);

    expect(fractionToPositionMs(0.5, 240_000)).toBe(120_000);
    expect(positionMsToFraction(60_000, 240_000)).toBeCloseTo(0.25);
    expect(fractionToBinIndex(0, 100)).toBe(0);
    expect(fractionToBinIndex(1, 100)).toBe(99);

    expect(reconcileWaveformDurationMs(245_000, 246_000, 240_000)).toBe(246_000);
    expect(reconcileWaveformDurationMs(245_000, 0, 240_000)).toBe(245_000);
    expect(reconcileWaveformDurationMs(0, 0, 240_000)).toBe(240_000);

    expect(formatHoverTimestamp(0)).toBe("0:00");
    expect(formatHoverTimestamp(125_400)).toBe("2:05");
    expect(formatHoverTimestamp(3_729_000)).toBe("1:02:09");
  });

  it("preserves peak transients during downsampling and aligns endpoints during upsampling", () => {
    const src = [0.1, 0.1, 1.0, 0.1, 0.1, 0.1, 0.1, 0.1];
    const down = resampleBand(src, 4);
    expect(down).toEqual([0.1, 1.0, 0.1, 0.1]);

    const up = resampleBand([0.0, 1.0], 5);
    expect(up[0]).toBeCloseTo(0.0);
    expect(up[2]).toBeCloseTo(0.5);
    expect(up[4]).toBeCloseTo(1.0);

    expect(resampleBand([], 10)).toEqual([]);
    const resampled = resampleWaveformBands(
      { low: [0.2, 0.8], mid: [0.1, 0.5], high: [0.0, 1.0] },
      3,
    );
    expect(resampled.low).toHaveLength(3);
    expect(resampled.mid).toHaveLength(3);
    expect(resampled.high[1]).toBeCloseTo(0.5);
  });

  it("exposes authentic Rekordbox 3Band and RGB palettes & blend specs", () => {
    expect(WAVEFORM_PALETTES["3band"]).toEqual({
      low: "#0054e2",
      mid: "#b3680a",
      high: "#f6ebd8",
    });
    expect(WAVEFORM_PALETTES.rgb).toEqual({
      low: "#ff0844",
      mid: "#00e676",
      high: "#00b0ff",
    });

    const threeBand = getBandRenderSpecs("3band");
    expect(threeBand.map((s) => s.blend)).toEqual([
      "source-over",
      "source-over",
      "source-over",
    ]);
    expect(threeBand[2].minHeight).toBe(1.5);

    const rgb = getBandRenderSpecs("rgb");
    expect(rgb.map((s) => s.blend)).toEqual([
      "source-over",
      "lighter",
      "lighter",
    ]);
  });
});

describe("WaveformCanvas interaction & playerStore concurrency", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    usePlayerStore.getState().reset();
  });

  it("renders hover timestamp tooltip on pointer move and clears on pointer leave", () => {
    const wf = makeWaveformFixture("tr-hover");
    const onSeek = vi.fn();

    render(
      <WaveformCanvas
        trackId="tr-hover"
        waveform={wf}
        status="complete"
        progressRatio={0.25}
        durationMs={200_000}
        mode="3band"
        disabled={false}
        canSeek={true}
        error={null}
        onSeekFraction={onSeek}
      />,
    );

    const slider = screen.getByRole("slider");
    Object.defineProperty(slider, "clientWidth", { value: 400, configurable: true });
    Object.defineProperty(slider, "clientHeight", { value: 44, configurable: true });
    vi.spyOn(slider, "getBoundingClientRect").mockReturnValue({
      left: 0,
      top: 0,
      width: 400,
      height: 44,
      right: 400,
      bottom: 44,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    });

    // Hover at 50% of 200,000 ms => 100s => 1:40
    fireEvent.pointerMove(slider, { clientX: 200 });
    expect(mockCtx.fillText).toHaveBeenCalledWith("1:40", expect.any(Number), expect.any(Number));

    mockCtx.fillText.mockClear();
    fireEvent.pointerLeave(slider);
    expect(mockCtx.fillText).not.toHaveBeenCalled();
  });

  it("handles pointer drag scrubbing and keyboard seek shortcuts accurately", () => {
    const wf = makeWaveformFixture("tr-seek");
    const onSeek = vi.fn();

    render(
      <WaveformCanvas
        trackId="tr-seek"
        waveform={wf}
        status="complete"
        progressRatio={0.5}
        durationMs={100_000}
        mode="3band"
        disabled={false}
        canSeek={true}
        error={null}
        onSeekFraction={onSeek}
      />,
    );

    const slider = screen.getByRole("slider");
    Object.defineProperty(slider, "clientWidth", { value: 500, configurable: true });
    Object.defineProperty(slider, "clientHeight", { value: 44, configurable: true });
    vi.spyOn(slider, "getBoundingClientRect").mockReturnValue({
      left: 100,
      top: 0,
      width: 500,
      height: 44,
      right: 600,
      bottom: 44,
      x: 100,
      y: 0,
      toJSON: () => ({}),
    });

    // Scrub gesture: pointerDown (uncommitted) -> pointerMove -> pointerUp (commit=true)
    fireEvent.pointerDown(slider, { button: 0, clientX: 200, pointerId: 1 });
    expect(onSeek).toHaveBeenLastCalledWith(0.2, false);

    fireEvent.pointerMove(slider, { clientX: 350, pointerId: 1 });
    expect(onSeek).toHaveBeenLastCalledWith(0.5, false);

    fireEvent.pointerUp(slider, { clientX: 400, pointerId: 1 });
    expect(onSeek).toHaveBeenLastCalledWith(0.6, true);

    // Keyboard shortcuts: ArrowRight (+5s), ArrowLeft (-5s), Home (0), End (1)
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    expect(onSeek).toHaveBeenLastCalledWith(0.55, true);

    fireEvent.keyDown(slider, { key: "ArrowLeft" });
    expect(onSeek).toHaveBeenLastCalledWith(0.45, true);

    fireEvent.keyDown(slider, { key: "Home" });
    expect(onSeek).toHaveBeenLastCalledWith(0, true);

    fireEvent.keyDown(slider, { key: "End" });
    expect(onSeek).toHaveBeenLastCalledWith(1, true);
  });

  it("switches instantly between 3Band and RGB without clearing or re-fetching waveform", () => {
    const wf = makeWaveformFixture("tr-mode");
    const onSeek = vi.fn();

    const { rerender } = render(
      <WaveformCanvas
        trackId="tr-mode"
        waveform={wf}
        status="complete"
        progressRatio={0.3}
        durationMs={200_000}
        mode="3band"
        disabled={false}
        canSeek={true}
        error={null}
        onSeekFraction={onSeek}
      />,
    );

    const slider = screen.getByRole("slider");
    Object.defineProperty(slider, "clientWidth", { value: 400, configurable: true });
    Object.defineProperty(slider, "clientHeight", { value: 44, configurable: true });

    mockCtx.fill.mockClear();
    rerender(
      <WaveformCanvas
        trackId="tr-mode"
        waveform={wf}
        status="complete"
        progressRatio={0.3}
        durationMs={200_000}
        mode="rgb"
        disabled={false}
        canSeek={true}
        error={null}
        onSeekFraction={onSeek}
      />,
    );

    expect(mockCtx.fill).toHaveBeenCalled();
  });

  it("rejects stale waveform progress events from superseded requests", () => {
    const store = usePlayerStore.getState();
    store.beginWaveformRequest("track-A", "req-A-1", 180_000);
    store.beginWaveformRequest("track-B", "req-B-2", 210_000);

    const staleWf = makeWaveformFixture("track-A");
    store.applyWaveformProgress({
      requestId: "req-A-1",
      trackId: "track-A",
      path: "C:\\a.mp3",
      status: "complete",
      progressRatio: 1,
      waveform: staleWf,
      error: null,
    });

    const stateAfterStale = usePlayerStore.getState();
    expect(stateAfterStale.currentTrackId).toBe("track-B");
    expect(stateAfterStale.waveform).toBeNull();
    expect(stateAfterStale.activeWaveformRequestId).toBe("req-B-2");
  });
});
