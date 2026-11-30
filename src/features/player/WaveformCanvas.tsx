import React, { useEffect, useRef } from "react";

interface WaveformCanvasProps {
  peaks: number[];
  progress: number;
  disabled: boolean;
  onSeekRatio: (ratio: number) => void;
}

export function WaveformCanvas({
  peaks,
  progress,
  disabled,
  onSeekRatio,
}: WaveformCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const draggingRef = useRef(false);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    if (width === 0 || height === 0) return;

    canvas.width = Math.floor(width * dpr);
    canvas.height = Math.floor(height * dpr);
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, width, height);

    const bars = peaks.length > 0 ? peaks : Array.from({ length: 120 }, () => 0.18);
    const barGap = 1.5;
    const barWidth = Math.max(1.5, (width - barGap * (bars.length - 1)) / bars.length);
    const clampedProgress = Math.max(0, Math.min(1, progress));

    const style = getComputedStyle(document.documentElement);
    const primaryColor = style.getPropertyValue("--primary").trim() || "#7c5cff";
    const mutedColor = style.getPropertyValue("--border").trim() || "#2d3244";

    for (let i = 0; i < bars.length; i += 1) {
      const amp = Math.max(0.08, Math.min(1, bars[i]));
      const barH = amp * (height - 4);
      const x = i * (barWidth + barGap);
      const y = (height - barH) / 2;
      const ratio = i / Math.max(1, bars.length - 1);

      ctx.fillStyle = ratio <= clampedProgress ? primaryColor : mutedColor;
      ctx.fillRect(x, y, barWidth, barH);
    }
  }, [peaks, progress]);

  const computeRatio = (clientX: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return 0;
    const rect = canvas.getBoundingClientRect();
    return Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
  };

  return (
    <canvas
      ref={canvasRef}
      onMouseDown={(e: React.MouseEvent<HTMLCanvasElement>) => {
        if (disabled) return;
        draggingRef.current = true;
        onSeekRatio(computeRatio(e.clientX));
      }}
      onMouseMove={(e) => {
        if (!draggingRef.current || disabled) return;
        onSeekRatio(computeRatio(e.clientX));
      }}
      onMouseUp={() => {
        draggingRef.current = false;
      }}
      onMouseLeave={() => {
        draggingRef.current = false;
      }}
      className={
        disabled
          ? "h-6 w-full opacity-40"
          : "h-6 w-full cursor-pointer"
      }
    />
  );
}
