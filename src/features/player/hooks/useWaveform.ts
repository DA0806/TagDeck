import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { cancelTrackWaveform, startTrackWaveform } from "../../../services/tauriCommands";
import { usePlayerStore } from "../../../stores/playerStore";
import type { TrackRecord } from "../../../types/track";
import type { WaveformProgressEvent } from "../waveform/types";

let nextRequestCounter = 1;

function createRequestId(trackId: string): string {
  nextRequestCounter += 1;
  return `wf-${trackId}-${Date.now()}-${nextRequestCounter}`;
}

function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in (window as unknown as Record<string, unknown>)
  );
}

/**
 * Coordinates progressive backend waveform computation, Tauri progress event listening,
 * cache hits, cancellation on track switching, and reload triggers after tag saves.
 */
export function useWaveform(track: TrackRecord | null, waveformRevision = 0): void {
  const trackId = track?.id ?? null;
  const trackPath = track?.path ?? null;
  const durationMs = track?.properties.durationMs ?? 0;

  useEffect(() => {
    if (!trackId || !trackPath) {
      usePlayerStore.getState().clearWaveform();
      return;
    }

    const requestId = createRequestId(trackId);
    const store = usePlayerStore.getState();
    store.beginWaveformRequest(trackId, requestId, durationMs);

    let disposed = false;
    let unlisten: (() => void) | null = null;

    const handleProgress = (event: WaveformProgressEvent) => {
      if (disposed) return;
      const current = usePlayerStore.getState();
      if (
        event.requestId !== current.activeWaveformRequestId ||
        event.trackId !== current.currentTrackId
      ) {
        return;
      }
      current.applyWaveformProgress(event);
    };

    const start = async () => {
      try {
        if (isTauriRuntime()) {
          unlisten = await listen<WaveformProgressEvent>("waveform://progress", (evt) => {
            handleProgress(evt.payload);
          });
        }

        if (disposed) return;
        const response = await startTrackWaveform(trackId, trackPath, durationMs, requestId);
        if (disposed) return;

        const current = usePlayerStore.getState();
        if (
          response.requestId !== current.activeWaveformRequestId ||
          response.trackId !== current.currentTrackId
        ) {
          return;
        }

        if (response.waveform) {
          current.applyWaveformSnapshot(response.waveform, response.cacheHit);
        }
      } catch (err) {
        if (disposed) return;
        const message = err instanceof Error ? err.message : String(err);
        usePlayerStore.getState().failWaveformRequest(requestId, message);
      }
    };

    void start();

    return () => {
      disposed = true;
      if (unlisten) {
        unlisten();
      }
      void cancelTrackWaveform(requestId).catch(() => {});
    };
  }, [trackId, trackPath, durationMs, waveformRevision]);
}
