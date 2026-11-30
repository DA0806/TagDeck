import { create } from "zustand";
import { subscribeWithSelector } from "zustand/middleware";

export interface PlayerState {
  currentTrackId: string | null;
  currentPath: string | null;
  isPlaying: boolean;
  positionMs: number;
  durationMs: number;
  volume: number;
  muted: boolean;
  mode: "native" | "webview" | "none";
  playbackError: string | null;
  waveformPeaks: number[];
  waveformLoading: boolean;
}

export interface PlayerActions {
  setPlaybackSnapshot: (partial: Partial<PlayerState>) => void;
  setWaveform: (peaks: number[], loading?: boolean) => void;
  reset: () => void;
}

export type PlayerStore = PlayerState & PlayerActions;

export const usePlayerStore = create<PlayerStore>()(
  subscribeWithSelector((set) => ({
    currentTrackId: null,
    currentPath: null,
    isPlaying: false,
    positionMs: 0,
    durationMs: 0,
    volume: 0.85,
    muted: false,
    mode: "none",
    playbackError: null,
    waveformPeaks: [],
    waveformLoading: false,

    setPlaybackSnapshot: (partial) => set(partial),
    setWaveform: (waveformPeaks, waveformLoading = false) =>
      set({ waveformPeaks, waveformLoading }),
    reset: () =>
      set({
        currentTrackId: null,
        currentPath: null,
        isPlaying: false,
        positionMs: 0,
        durationMs: 0,
        mode: "none",
        playbackError: null,
        waveformPeaks: [],
        waveformLoading: false,
      }),
  })),
);
