import React, { useCallback, useEffect, useRef, useState } from "react";
import { renderClubWaveformFrame, WaveformStaticCache } from "./waveform/renderer";
import {
  formatHoverTimestamp,
  fractionToPositionMs,
  pointerXToFraction,
  positionMsToFraction,
} from "./waveform/timeline";
import type {
  WaveformData,
  WaveformMode,
  WaveformProgressStatus,
} from "./waveform/types";

export interface WaveformCanvasProps {
  trackId: string | null;
  waveform: WaveformData | null;
  status: WaveformProgressStatus | "idle";
  progressRatio: number;
  durationMs: number;
  mode: WaveformMode;
  disabled: boolean;
  canSeek: boolean;
  error: string | null;
  ariaLabel?: string;
  onSeekFraction: (fraction: number, commit?: boolean) => void;
}

export function WaveformCanvas({
  trackId,
  waveform,
  status,
  progressRatio,
  durationMs,
  mode,
  disabled,
  canSeek,
  error,
  ariaLabel = "Audio waveform scrubber",
  onSeekFraction,
}: WaveformCanvasProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const staticCacheRef = useRef<WaveformStaticCache>(new WaveformStaticCache());
  const draggingRef = useRef(false);

  const [size, setSize] = useState<{ width: number; height: number }>({
    width: 0,
    height: 44,
  });
  const [hoverFraction, setHoverFraction] = useState<number | null>(null);
  const [scrubFraction, setScrubFraction] = useState<number | null>(null);

  // Clear scrub state on track switch
  useEffect(() => {
    draggingRef.current = false;
    setScrubFraction(null);
    setHoverFraction(null);
    staticCacheRef.current.invalidate();
  }, [trackId]);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const measure = () => {
      const nextW = Math.max(0, Math.floor(el.clientWidth));
      const nextH = Math.max(24, Math.floor(el.clientHeight || 44));
      setSize((prev) =>
        prev.width === nextW && prev.height === nextH
          ? prev
          : { width: nextW, height: nextH },
      );
    };

    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => measure());
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const displayedProgress =
    scrubFraction !== null ? scrubFraction : Math.max(0, Math.min(1, progressRatio));

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const width = size.width > 0 ? size.width : canvas.clientWidth;
    const height = size.height > 0 ? size.height : canvas.clientHeight || 44;
    if (width <= 0 || height <= 0) return;

    const dpr = typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1;
    const targetPhysW = Math.max(1, Math.round(width * dpr));
    const targetPhysH = Math.max(1, Math.round(height * dpr));
    if (canvas.width !== targetPhysW || canvas.height !== targetPhysH) {
      canvas.width = targetPhysW;
      canvas.height = targetPhysH;
    }

    const bands = waveform?.bands ?? { low: [], mid: [], high: [] };
    const cacheKey = `${trackId ?? "none"}:${waveform?.analyzedBins ?? 0}:${waveform?.complete ? "1" : "0"}:${waveform?.durationMs ?? 0}`;

    renderClubWaveformFrame(ctx, {
      width,
      height,
      bands,
      totalBins: waveform?.totalBins,
      analyzedBins: waveform?.analyzedBins,
      progress: displayedProgress,
      hoverFraction,
      durationMs,
      mode,
      staticCache: staticCacheRef.current,
      cacheKey,
      dpr,
    });
  }, [
    trackId,
    waveform,
    displayedProgress,
    hoverFraction,
    durationMs,
    mode,
    size.width,
    size.height,
  ]);

  const computeFraction = useCallback((clientX: number): number => {
    const canvas = canvasRef.current;
    if (!canvas) return 0;
    const rect = canvas.getBoundingClientRect();
    return pointerXToFraction(clientX, rect.left, rect.width);
  }, []);

  const isInteractive = !disabled && canSeek && durationMs > 0;

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!isInteractive || e.button !== 0) return;
    e.currentTarget.setPointerCapture?.(e.pointerId);
    draggingRef.current = true;
    const fraction = computeFraction(e.clientX);
    setScrubFraction(fraction);
    setHoverFraction(fraction);
    onSeekFraction(fraction, false);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (disabled || durationMs <= 0) return;
    const fraction = computeFraction(e.clientX);
    setHoverFraction(fraction);
    if (draggingRef.current && isInteractive) {
      setScrubFraction(fraction);
      onSeekFraction(fraction, false);
    }
  };

  const finishScrub = (e: React.PointerEvent<HTMLCanvasElement>, commit: boolean) => {
    if (!draggingRef.current) return;
    draggingRef.current = false;
    try {
      e.currentTarget.releasePointerCapture?.(e.pointerId);
    } catch {
      // Ignore if pointer capture already released
    }
    if (commit && isInteractive) {
      const fraction = computeFraction(e.clientX);
      setScrubFraction(null);
      onSeekFraction(fraction, true);
    } else {
      setScrubFraction(null);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLCanvasElement>) => {
    if (!isInteractive) return;
    const currentMs = displayedProgress * durationMs;
    let nextMs: number | null = null;
    if (e.key === "ArrowLeft") nextMs = Math.max(0, currentMs - 5000);
    else if (e.key === "ArrowRight") nextMs = Math.min(durationMs, currentMs + 5000);
    else if (e.key === "Home") nextMs = 0;
    else if (e.key === "End") nextMs = durationMs;
    if (nextMs === null) return;

    e.preventDefault();
    const frac = positionMsToFraction(nextMs, durationMs);
    onSeekFraction(frac, true);
  };

  const currentPosMs = fractionToPositionMs(displayedProgress, durationMs);

  return (
    <div
      ref={containerRef}
      className="relative h-[44px] w-full overflow-hidden rounded-[4px] border border-white/10 bg-black"
      data-testid="waveform-stage"
    >
      <canvas
        ref={canvasRef}
        role="slider"
        tabIndex={isInteractive ? 0 : -1}
        aria-label={ariaLabel}
        aria-valuemin={0}
        aria-valuemax={durationMs}
        aria-valuenow={currentPosMs}
        aria-valuetext={formatHoverTimestamp(currentPosMs)}
        aria-disabled={!isInteractive}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={(e) => finishScrub(e, true)}
        onPointerCancel={(e) => finishScrub(e, false)}
        onPointerLeave={() => {
          if (!draggingRef.current) {
            setHoverFraction(null);
          }
        }}
        onKeyDown={handleKeyDown}
        className={
          isInteractive
            ? "block h-full w-full cursor-pointer touch-none outline-none focus-visible:ring-1 focus-visible:ring-primary"
            : disabled
              ? "block h-full w-full opacity-45"
              : "block h-full w-full opacity-90"
        }
      />

      {status === "processing" && !waveform && (
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/50 text-[10px] font-medium tracking-wide text-zinc-300">
          Analizando waveform...
        </div>
      )}

      {status === "failed" && error && !waveform && (
        <div
          className="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/75 px-2 text-center text-[10px] text-amber-300"
          title={error}
        >
          {error}
        </div>
      )}
    </div>
  );
}
