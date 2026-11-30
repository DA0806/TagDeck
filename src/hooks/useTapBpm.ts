import { useCallback, useRef, useState } from "react";

export function useTapBpm(onBpmCalculated: (bpm: number) => void) {
  const tapsRef = useRef<number[]>([]);
  const [tapCount, setTapCount] = useState(0);
  const [measuredBpm, setMeasuredBpm] = useState<number | null>(null);

  const tap = useCallback(() => {
    const now = performance.now();
    const prev = tapsRef.current;
    if (prev.length > 0 && now - prev[prev.length - 1] > 2200) {
      tapsRef.current = [now];
      setTapCount(1);
      setMeasuredBpm(null);
      return;
    }

    const updated = [...prev, now].slice(-12);
    tapsRef.current = updated;
    setTapCount(updated.length);

    if (updated.length >= 2) {
      const intervals: number[] = [];
      for (let i = 1; i < updated.length; i += 1) {
        intervals.push(updated[i] - updated[i - 1]);
      }
      const avgMs =
        intervals.reduce((sum, val) => sum + val, 0) / intervals.length;
      if (avgMs > 100) {
        const bpm = Math.round((60000 / avgMs) * 100) / 100;
        const clamped = Math.min(300, Math.max(30, bpm));
        setMeasuredBpm(clamped);
        onBpmCalculated(clamped);
      }
    }
  }, [onBpmCalculated]);

  const reset = useCallback(() => {
    tapsRef.current = [];
    setTapCount(0);
    setMeasuredBpm(null);
  }, []);

  return { tap, reset, tapCount, measuredBpm };
}
