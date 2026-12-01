import { create } from "zustand";
import type {
  WaveformData,
  WaveformProgressEvent,
  WaveformProgressStatus,
} from "../features/player/waveform/types";
import type { PlaybackStatus } from "../services/tauriCommands";

interface PlayerState {
  currentTrackId: string | null;
  isPlaying: boolean;
  isPaused: boolean;
  ended: boolean;
  canSeek: boolean;
  positionMs: number;
  durationMs: number;
  sampleRateHz: number | null;
  channels: number | null;
  volume: number;
  muted: boolean;
  mode: "native" | "webview" | "none";
  playbackGeneration: number;
  seekGeneration: number;
  error: string | null;
  waveform: WaveformData | null;
  waveformStatus: WaveformProgressStatus | "idle";
  waveformProgress: number;
  waveformError: string | null;
  activeWaveformRequestId: string | null;
  waveformLoading: boolean;
  syncStatus: (status: PlaybackStatus) => void;
  setPositionMs: (positionMs: number) => void;
  beginWaveformRequest: (
    trackId: string,
    requestId: string,
    fallbackDurationMs?: number,
  ) => void;
  applyWaveformSnapshot: (waveform: WaveformData, cacheHit: boolean) => void;
  applyWaveformProgress: (event: WaveformProgressEvent) => void;
  failWaveformRequest: (requestId: string, error: string) => void;
  clearWaveform: () => void;
  setVolume: (volume: number) => void;
  setMuted: (muted: boolean) => void;
  setError: (error: string | null) => void;
  reset: () => void;
}

export const usePlayerStore = create<PlayerState>((set) => ({
  currentTrackId: null,
  isPlaying: false,
  isPaused: false,
  ended: false,
  canSeek: false,
  positionMs: 0,
  durationMs: 0,
  sampleRateHz: null,
  channels: null,
  volume: 0.85,
  muted: false,
  mode: "none",
  playbackGeneration: 0,
  seekGeneration: 0,
  error: null,
  waveform: null,
  waveformStatus: "idle",
  waveformProgress: 0,
  waveformError: null,
  activeWaveformRequestId: null,
  waveformLoading: false,

  syncStatus: (status) =>
    set((state) => {
      const sameTrack = state.currentTrackId === status.trackId;
      const nextDuration =
        status.durationMs > 0
          ? status.durationMs
          : sameTrack
            ? state.waveform?.durationMs ?? state.durationMs
            : 0;
      return {
        currentTrackId: status.trackId,
        isPlaying: status.isPlaying,
        isPaused: status.isPaused,
        ended: status.ended,
        canSeek: status.canSeek,
        positionMs: status.positionMs,
        durationMs: nextDuration,
        sampleRateHz: status.sampleRateHz,
        channels: status.channels,
        volume: status.volume,
        muted: status.muted,
        mode: status.mode,
        playbackGeneration: status.playbackGeneration,
        seekGeneration: status.seekGeneration,
        error: status.error,
      };
    }),

  setPositionMs: (positionMs) => set({ positionMs }),

  beginWaveformRequest: (trackId, requestId, fallbackDurationMs) =>
    set((state) => ({
      currentTrackId: trackId,
      activeWaveformRequestId: requestId,
      waveform: state.currentTrackId === trackId ? state.waveform : null,
      waveformStatus: "queued",
      waveformProgress: 0,
      waveformError: null,
      waveformLoading: true,
      durationMs:
        state.currentTrackId === trackId && state.durationMs > 0
          ? state.durationMs
          : fallbackDurationMs && fallbackDurationMs > 0
            ? fallbackDurationMs
            : state.durationMs,
    })),

  applyWaveformSnapshot: (waveform, cacheHit) =>
    set((state) => ({
      waveform,
      waveformStatus: waveform.complete ? "complete" : "processing",
      waveformProgress: waveform.complete
        ? 1
        : waveform.totalBins > 0
          ? Math.min(1, waveform.analyzedBins / waveform.totalBins)
          : cacheHit
            ? 1
            : state.waveformProgress,
      waveformError: null,
      waveformLoading: !waveform.complete,
      durationMs:
        waveform.durationMs > 0 && (state.durationMs === 0 || waveform.complete)
          ? Math.max(state.durationMs, waveform.durationMs)
          : state.durationMs,
    })),

  applyWaveformProgress: (event) =>
    set((state) => {
      if (event.requestId !== state.activeWaveformRequestId) {
        return state;
      }
      if (event.status === "failed") {
        return {
          waveformStatus: "failed",
          waveformError: event.error ?? "Waveform analysis failed",
          waveformLoading: false,
        };
      }
      if (event.status === "cancelled") {
        return {
          waveformStatus: "cancelled",
          waveformLoading: false,
        };
      }
      const nextWaveform = event.waveform ?? state.waveform;
      const nextDuration =
        nextWaveform && nextWaveform.durationMs > 0
          ? state.durationMs > 0 && !nextWaveform.complete
            ? state.durationMs
            : nextWaveform.durationMs
          : state.durationMs;
      return {
        waveform: nextWaveform,
        waveformStatus: event.status,
        waveformProgress: event.progressRatio,
        waveformError: event.error,
        waveformLoading: event.status !== "complete",
        durationMs: nextDuration,
      };
    }),

  failWaveformRequest: (requestId, error) =>
    set((state) => {
      if (state.activeWaveformRequestId !== requestId) {
        return state;
      }
      return {
        waveformStatus: "failed",
        waveformError: error,
        waveformLoading: false,
      };
    }),

  clearWaveform: () =>
    set({
      waveform: null,
      waveformStatus: "idle",
      waveformProgress: 0,
      waveformError: null,
      activeWaveformRequestId: null,
      waveformLoading: false,
    }),

  setVolume: (volume) => set({ volume }),
  setMuted: (muted) => set({ muted }),
  setError: (error) => set({ error }),

  reset: () =>
    set({
      currentTrackId: null,
      isPlaying: false,
      isPaused: false,
      ended: false,
      canSeek: false,
      positionMs: 0,
      durationMs: 0,
      sampleRateHz: null,
      channels: null,
      mode: "none",
      playbackGeneration: 0,
      seekGeneration: 0,
      error: null,
      waveform: null,
      waveformStatus: "idle",
      waveformProgress: 0,
      waveformError: null,
      activeWaveformRequestId: null,
      waveformLoading: false,
    }),
}));
