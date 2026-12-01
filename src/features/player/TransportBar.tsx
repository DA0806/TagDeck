import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  AlertCircle,
  Pause,
  Play,
  Redo2,
  RotateCcw,
  Save,
  SkipBack,
  SkipForward,
  Undo2,
  Volume2,
  VolumeX,
} from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import {
  Slider,
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/primitives";
import { useTranslation } from "@/i18n/useTranslation";
import { tauriCommands } from "@/services/tauriCommands";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import { usePlayerStore } from "@/stores/playerStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { formatDurationMs } from "@/utils/formatters";
import type { TrackRecord } from "@/types/track";
import { useWaveform } from "./hooks/useWaveform";
import { WaveformCanvas } from "./WaveformCanvas";
import {
  fractionToPositionMs,
  positionMsToFraction,
  reconcileWaveformDurationMs,
} from "./waveform/timeline";

interface TransportBarProps {
  onSaveAll: () => void;
  onRegisterPlayTrack: (fn: (track: TrackRecord) => Promise<void>) => void;
  onRegisterTogglePlay: (fn: () => Promise<void>) => void;
}

function isUnsupportedPlaybackError(err: unknown): boolean {
  const text = err instanceof Error ? err.message : String(err);
  return text.includes("UnsupportedFormat") || text.toLowerCase().includes("unsupported");
}

export function TransportBar({
  onSaveAll,
  onRegisterPlayTrack,
  onRegisterTogglePlay,
}: TransportBarProps) {
  const t = useTranslation();
  const tracks = useLibraryStore((s) => s.tracks);
  const selectedCount = useLibraryStore((s) => s.selectedIds.length);
  const statusText = useLibraryStore((s) => s.statusText);
  const isImporting = useLibraryStore((s) => s.isImporting);
  const importProgress = useLibraryStore((s) => s.importProgress);

  const drafts = useEditorStore((s) => s.drafts);
  const undoCount = useEditorStore((s) => s.undoStack.length);
  const redoCount = useEditorStore((s) => s.redoStack.length);
  const isSaving = useEditorStore((s) => s.isSaving);
  const undo = useEditorStore((s) => s.undo);
  const redo = useEditorStore((s) => s.redo);
  const discardAll = useEditorStore((s) => s.discardAll);

  const currentTrackId = usePlayerStore((s) => s.currentTrackId);
  const isPlaying = usePlayerStore((s) => s.isPlaying);
  const canSeek = usePlayerStore((s) => s.canSeek);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const mode = usePlayerStore((s) => s.mode);
  const error = usePlayerStore((s) => s.error);
  const waveform = usePlayerStore((s) => s.waveform);
  const waveformStatus = usePlayerStore((s) => s.waveformStatus);
  const waveformError = usePlayerStore((s) => s.waveformError);
  const syncStatus = usePlayerStore((s) => s.syncStatus);
  const setPositionMs = usePlayerStore((s) => s.setPositionMs);
  const setError = usePlayerStore((s) => s.setError);

  const volume = useSettingsStore((s) => s.settings.playerVolume);
  const muted = useSettingsStore((s) => s.settings.playerMuted);
  const waveformColorMode = useSettingsStore(
    (s) => s.settings.waveformColorMode ?? "3band",
  );
  const updateSettings = useSettingsStore((s) => s.updateSettings);

  const webAudioRef = useRef<HTMLAudioElement | null>(null);
  const playRequestGenRef = useRef(0);
  const seekInFlightRef = useRef(false);
  const pendingSeekMsRef = useRef<number | null>(null);

  // Interpolation anchor strictly while playing
  const anchorPosMsRef = useRef(0);
  const anchorPerfMsRef = useRef(0);
  const [displayPosMs, setDisplayPosMs] = useState(0);

  const dirtyCount = Object.keys(drafts).length;
  const currentTrack = tracks.find((tr) => tr.id === currentTrackId) ?? null;

  useWaveform(currentTrack, currentTrack?.properties.modifiedAtMs ?? 0);

  const effectiveDurationMs = reconcileWaveformDurationMs(
    waveform?.durationMs,
    durationMs,
    currentTrack?.properties.durationMs,
  );

  // Keep local interpolated readout synchronized with authoritative store positionMs
  useEffect(() => {
    anchorPosMsRef.current = positionMs;
    anchorPerfMsRef.current =
      typeof performance !== "undefined" ? performance.now() : Date.now();
    setDisplayPosMs(positionMs);
  }, [positionMs, currentTrackId]);

  // Smooth rAF playhead interpolation strictly when actively playing
  useEffect(() => {
    if (!isPlaying || effectiveDurationMs <= 0) {
      return;
    }
    if (typeof requestAnimationFrame === "undefined") return;

    let rafId = 0;
    const tick = () => {
      const now = typeof performance !== "undefined" ? performance.now() : Date.now();
      const elapsed = Math.max(0, now - anchorPerfMsRef.current);
      const next = Math.min(effectiveDurationMs, anchorPosMsRef.current + elapsed);
      setDisplayPosMs(next);
      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [isPlaying, effectiveDurationMs]);

  const cleanupWebAudio = useCallback(() => {
    if (webAudioRef.current) {
      webAudioRef.current.pause();
      webAudioRef.current.removeAttribute("src");
      webAudioRef.current.load();
    }
  }, []);

  const playTrack = useCallback(
    async (track: TrackRecord) => {
      const requestGen = ++playRequestGenRef.current;
      seekInFlightRef.current = false;
      pendingSeekMsRef.current = null;

      if (track.status === "corrupted" || track.status === "unsupported") {
        cleanupWebAudio();
        syncStatus({
          trackId: track.id,
          path: track.path,
          isPlaying: false,
          isPaused: false,
          ended: false,
          canSeek: false,
          positionMs: 0,
          durationMs: track.properties.durationMs,
          sampleRateHz: track.properties.sampleRateHz,
          channels: track.properties.channels,
          volume,
          muted,
          mode: "none",
          playbackGeneration: 0,
          seekGeneration: 0,
          error: t.player.unsupportedPlayback,
        });
        return;
      }

      cleanupWebAudio();
      syncStatus({
        trackId: track.id,
        path: track.path,
        isPlaying: false,
        isPaused: false,
        ended: false,
        canSeek: true,
        positionMs: 0,
        durationMs: track.properties.durationMs,
        sampleRateHz: track.properties.sampleRateHz,
        channels: track.properties.channels,
        volume,
        muted,
        mode: "native",
        playbackGeneration: 0,
        seekGeneration: 0,
        error: null,
      });

      try {
        const status = await tauriCommands.playerLoadAndPlay(
          track.id,
          track.path,
          volume,
          muted,
        );
        if (requestGen !== playRequestGenRef.current) return;
        syncStatus(status);
      } catch (err) {
        if (requestGen !== playRequestGenRef.current) return;

        // Only fall back to WebView <audio> via Tauri asset protocol when format is unsupported natively
        if (isUnsupportedPlaybackError(err)) {
          try {
            await tauriCommands.playerStop();
            const canonicalPath = await tauriCommands.allowAudioAssetFile(track.path);
            if (requestGen !== playRequestGenRef.current) return;
            const el = webAudioRef.current;
            if (el) {
              el.src = convertFileSrc(canonicalPath);
              el.volume = muted ? 0 : volume;
              await el.play();
              if (requestGen !== playRequestGenRef.current) {
                el.pause();
                return;
              }
              syncStatus({
                trackId: track.id,
                path: track.path,
                isPlaying: true,
                isPaused: false,
                ended: false,
                canSeek: true,
                positionMs: 0,
                durationMs: track.properties.durationMs,
                sampleRateHz: track.properties.sampleRateHz,
                channels: track.properties.channels,
                volume,
                muted,
                mode: "webview",
                playbackGeneration: 0,
                seekGeneration: 0,
                error: null,
              });
              return;
            }
          } catch {
            // Fall through to unsupported state below
          }
        }

        const errMessage = err instanceof Error ? err.message : String(err);
        syncStatus({
          trackId: track.id,
          path: track.path,
          isPlaying: false,
          isPaused: false,
          ended: false,
          canSeek: false,
          positionMs: 0,
          durationMs: track.properties.durationMs,
          sampleRateHz: track.properties.sampleRateHz,
          channels: track.properties.channels,
          volume,
          muted,
          mode: "none",
          playbackGeneration: 0,
          seekGeneration: 0,
          error: isUnsupportedPlaybackError(err)
            ? t.player.unsupportedPlayback
            : errMessage,
        });
      }
    },
    [cleanupWebAudio, muted, syncStatus, t.player.unsupportedPlayback, volume],
  );

  const togglePlayPause = useCallback(async () => {
    if (!currentTrack) {
      if (tracks.length > 0) {
        const selId = useLibraryStore.getState().selectedIds[0];
        const target = tracks.find((tr) => tr.id === selId) ?? tracks[0];
        await playTrack(target);
      }
      return;
    }

    if (mode === "webview" && webAudioRef.current) {
      if (webAudioRef.current.paused) {
        await webAudioRef.current.play();
        const st = usePlayerStore.getState();
        syncStatus({
          trackId: currentTrack.id,
          path: currentTrack.path,
          isPlaying: true,
          isPaused: false,
          ended: false,
          canSeek: true,
          positionMs: Math.round(webAudioRef.current.currentTime * 1000),
          durationMs: effectiveDurationMs,
          sampleRateHz: currentTrack.properties.sampleRateHz,
          channels: currentTrack.properties.channels,
          volume,
          muted,
          mode: "webview",
          playbackGeneration: st.playbackGeneration,
          seekGeneration: st.seekGeneration,
          error: null,
        });
      } else {
        webAudioRef.current.pause();
        const exactMs = Math.round(webAudioRef.current.currentTime * 1000);
        const st = usePlayerStore.getState();
        syncStatus({
          trackId: currentTrack.id,
          path: currentTrack.path,
          isPlaying: false,
          isPaused: true,
          ended: false,
          canSeek: true,
          positionMs: exactMs,
          durationMs: effectiveDurationMs,
          sampleRateHz: currentTrack.properties.sampleRateHz,
          channels: currentTrack.properties.channels,
          volume,
          muted,
          mode: "webview",
          playbackGeneration: st.playbackGeneration,
          seekGeneration: st.seekGeneration,
          error: null,
        });
      }
      return;
    }

    if (mode === "native") {
      try {
        const st = await tauriCommands.playerTogglePlayPause();
        syncStatus(st);
      } catch (err) {
        toast.error(String(err));
      }
      return;
    }

    await playTrack(currentTrack);
  }, [
    currentTrack,
    effectiveDurationMs,
    mode,
    muted,
    playTrack,
    syncStatus,
    tracks,
    volume,
  ]);

  useEffect(() => {
    onRegisterPlayTrack(playTrack);
    onRegisterTogglePlay(togglePlayPause);
  }, [onRegisterPlayTrack, onRegisterTogglePlay, playTrack, togglePlayPause]);

  // Authoritative 100ms native clock synchronization while actively playing
  useEffect(() => {
    if (mode !== "native" || !isPlaying) return;
    let active = true;
    const timer = window.setInterval(() => {
      const requestGen = playRequestGenRef.current;
      tauriCommands
        .playerGetStatus()
        .then((st) => {
          if (!active || requestGen !== playRequestGenRef.current) return;
          if (seekInFlightRef.current) return;
          if (st.trackId !== usePlayerStore.getState().currentTrackId) return;
          syncStatus(st);
        })
        .catch(() => {});
    }, 100);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [isPlaying, mode, syncStatus]);

  const handleStepTrack = (delta: -1 | 1) => {
    if (tracks.length === 0) return;
    const idx = currentTrack
      ? tracks.findIndex((tr) => tr.id === currentTrack.id)
      : 0;
    const nextIdx = (idx + delta + tracks.length) % tracks.length;
    void playTrack(tracks[nextIdx]);
  };

  const dispatchSingleFlightSeek = useCallback(
    async (targetMs: number, trackId: string, requestGen: number) => {
      if (seekInFlightRef.current) {
        pendingSeekMsRef.current = targetMs;
        return;
      }

      seekInFlightRef.current = true;
      let nextToRun: number | null = targetMs;

      try {
        while (nextToRun !== null) {
          const ms = nextToRun;
          pendingSeekMsRef.current = null;
          const st = await tauriCommands.playerSeek(ms, trackId);
          if (requestGen !== playRequestGenRef.current) {
            break;
          }
          anchorPosMsRef.current = st.positionMs;
          anchorPerfMsRef.current =
            typeof performance !== "undefined" ? performance.now() : Date.now();
          setDisplayPosMs(st.positionMs);
          syncStatus(st);
          nextToRun = pendingSeekMsRef.current;
        }
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setError(message);
        toast.error(`${t.player.seekFailed}: ${message}`);
      } finally {
        seekInFlightRef.current = false;
        pendingSeekMsRef.current = null;
      }
    },
    [setError, syncStatus, t.player.seekFailed],
  );

  const handleSeekFraction = useCallback(
    (fraction: number, commit = true) => {
      if (!currentTrack || effectiveDurationMs <= 0) return;
      const nextMs = fractionToPositionMs(fraction, effectiveDurationMs);

      if (mode === "webview" && webAudioRef.current) {
        try {
          webAudioRef.current.currentTime = nextMs / 1000;
          anchorPosMsRef.current = nextMs;
          anchorPerfMsRef.current =
            typeof performance !== "undefined" ? performance.now() : Date.now();
          setDisplayPosMs(nextMs);
          setPositionMs(nextMs);
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          setError(message);
          toast.error(`${t.player.seekFailed}: ${message}`);
        }
        return;
      }

      if (mode === "native") {
        anchorPosMsRef.current = nextMs;
        anchorPerfMsRef.current =
          typeof performance !== "undefined" ? performance.now() : Date.now();
        setDisplayPosMs(nextMs);
        setPositionMs(nextMs);

        if (commit || !seekInFlightRef.current) {
          void dispatchSingleFlightSeek(
            nextMs,
            currentTrack.id,
            playRequestGenRef.current,
          );
        } else {
          pendingSeekMsRef.current = nextMs;
        }
      }
    },
    [
      currentTrack,
      dispatchSingleFlightSeek,
      effectiveDurationMs,
      mode,
      setError,
      setPositionMs,
      t.player.seekFailed,
    ],
  );

  const handleVolumeChange = (nextVol: number, nextMuted: boolean) => {
    void updateSettings({ playerVolume: nextVol, playerMuted: nextMuted });
    if (webAudioRef.current) {
      webAudioRef.current.volume = nextMuted ? 0 : nextVol;
    }
    if (mode === "native") {
      void tauriCommands.playerSetVolume(nextVol, nextMuted);
    }
  };

  const toggleWaveformColorMode = () => {
    const nextMode = waveformColorMode === "3band" ? "rgb" : "3band";
    void updateSettings({ waveformColorMode: nextMode });
  };

  const progressRatio = positionMsToFraction(displayPosMs, effectiveDurationMs);
  const waveformSeekEnabled =
    Boolean(currentTrack) &&
    canSeek &&
    effectiveDurationMs > 0 &&
    !error;

  return (
    <footer className="flex h-[62px] shrink-0 items-center justify-between gap-3 border-t border-border bg-surface px-3 select-none">
      {/* WebView asset fallback element strictly for formats not natively decodable */}
      <audio
        ref={webAudioRef}
        onTimeUpdate={(e) => {
          if (mode === "webview") {
            setPositionMs(Math.round(e.currentTarget.currentTime * 1000));
          }
        }}
        onEnded={() => {
          if (mode === "webview" && currentTrack) {
            const st = usePlayerStore.getState();
            syncStatus({
              trackId: currentTrack.id,
              path: currentTrack.path,
              isPlaying: false,
              isPaused: false,
              ended: true,
              canSeek: true,
              positionMs: effectiveDurationMs,
              durationMs: effectiveDurationMs,
              sampleRateHz: currentTrack.properties.sampleRateHz,
              channels: currentTrack.properties.channels,
              volume,
              muted,
              mode: "webview",
              playbackGeneration: st.playbackGeneration,
              seekGeneration: st.seekGeneration,
              error: null,
            });
          }
        }}
      />

      {/* Left: Transport Controls & Active Track Info */}
      <div className="flex min-w-[180px] lg:min-w-[220px] max-w-[260px] shrink items-center gap-2">
        <div className="flex items-center gap-1">
          <Button
            variant="ghost"
            size="icon"
            aria-label={t.player.previous}
            disabled={tracks.length === 0}
            onClick={() => handleStepTrack(-1)}
          >
            <SkipBack />
          </Button>
          <Button
            variant="secondary"
            size="icon"
            aria-label={isPlaying ? t.player.pause : t.player.play}
            disabled={tracks.length === 0}
            onClick={() => void togglePlayPause()}
          >
            {isPlaying ? <Pause /> : <Play />}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label={t.player.next}
            disabled={tracks.length === 0}
            onClick={() => handleStepTrack(1)}
          >
            <SkipForward />
          </Button>
        </div>

        <div className="min-w-0 flex-1">
          <div className="truncate text-xs font-medium text-foreground">
            {currentTrack
              ? currentTrack.metadata.title || currentTrack.fileName
              : t.player.noTrack}
          </div>
          {error ? (
            <div className="flex items-center gap-1 truncate text-[10px] text-warning">
              <AlertCircle className="size-3 shrink-0" />
              <span className="truncate">{error}</span>
            </div>
          ) : (
            <div className="truncate text-[10px] text-muted-foreground">
              {currentTrack?.metadata.artist || "—"}
            </div>
          )}
        </div>
      </div>

      {/* Center: Rekordbox-Style Waveform Stage + Timecodes + Mode Toggle + Volume */}
      <div className="flex min-w-0 flex-1 items-center gap-2 lg:gap-2.5 max-w-3xl">
        <span className="font-mono-tabular text-[11px] text-muted-foreground w-10 text-right shrink-0">
          {formatDurationMs(displayPosMs)}
        </span>

        <div className="min-w-0 flex-1">
          <WaveformCanvas
            trackId={currentTrack?.id ?? null}
            waveform={waveform}
            status={waveformStatus}
            progressRatio={progressRatio}
            durationMs={effectiveDurationMs}
            mode={waveformColorMode}
            disabled={!currentTrack || Boolean(error)}
            canSeek={waveformSeekEnabled}
            error={waveformError}
            ariaLabel={t.player.waveformAriaLabel}
            onSeekFraction={handleSeekFraction}
          />
        </div>

        <span className="font-mono-tabular text-[11px] text-muted-foreground w-10 shrink-0">
          {formatDurationMs(effectiveDurationMs)}
        </span>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              onClick={toggleWaveformColorMode}
              className="hidden sm:inline-flex h-5 shrink-0 items-center rounded border border-border bg-surface-elevated px-1.5 font-mono-tabular text-[9px] font-semibold uppercase tracking-wider text-muted-foreground hover:border-primary/50 hover:text-foreground cursor-pointer"
              aria-label={t.settings.waveformColorMode}
            >
              {waveformColorMode === "3band" ? "3B" : "RGB"}
            </button>
          </TooltipTrigger>
          <TooltipContent>{t.settings.waveformColorMode}</TooltipContent>
        </Tooltip>

        <div className="hidden md:flex items-center gap-1.5 w-24 lg:w-28 shrink-0">
          <button
            type="button"
            aria-label={muted ? t.player.unmute : t.player.mute}
            onClick={() => handleVolumeChange(volume, !muted)}
            className="rounded p-1 text-muted-foreground hover:text-foreground cursor-pointer"
          >
            {muted || volume === 0 ? (
              <VolumeX className="size-3.5" />
            ) : (
              <Volume2 className="size-3.5" />
            )}
          </button>
          <Slider
            min={0}
            max={1}
            step={0.02}
            value={[muted ? 0 : volume]}
            onValueChange={([v]) => handleVolumeChange(v ?? 0.85, false)}
          />
        </div>
      </div>

      {/* Right: Selection Status, Undo/Redo & Save/Discard Commit Bar */}
      <div className="flex items-center gap-2 shrink-0">
        <div className="hidden xl:flex flex-col items-end text-[10px] text-muted-foreground mr-1">
          <span>
            {selectedCount} / {tracks.length} {t.library.selectedCount}
          </span>
          <span className="text-foreground/80">
            {isImporting && importProgress
              ? `${importProgress.processed}/${importProgress.total} ${importProgress.currentFile}`
              : statusText
                ? statusText
                : dirtyCount > 0
                  ? `${dirtyCount} ${t.library.modifiedCount}`
                  : t.status.ready}
          </span>
        </div>

        <div className="flex items-center gap-1 border-r border-border pr-2">
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                aria-label={t.actions.undo}
                disabled={undoCount === 0}
                onClick={undo}
              >
                <Undo2 />
              </Button>
            </TooltipTrigger>
            <TooltipContent>{t.actions.undo} (Ctrl+Z)</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                aria-label={t.actions.redo}
                disabled={redoCount === 0}
                onClick={redo}
              >
                <Redo2 />
              </Button>
            </TooltipTrigger>
            <TooltipContent>{t.actions.redo} (Ctrl+Y)</TooltipContent>
          </Tooltip>
        </div>

        <Button
          variant="outline"
          size="sm"
          disabled={dirtyCount === 0 || isSaving}
          onClick={discardAll}
        >
          <RotateCcw data-icon="inline-start" />
          <span className="hidden sm:inline">{t.actions.discardChanges}</span>
        </Button>

        <Button
          variant="default"
          size="sm"
          disabled={dirtyCount === 0 || isSaving}
          onClick={onSaveAll}
          title="Ctrl+S"
        >
          <Save data-icon="inline-start" />
          <span>
            {t.actions.saveChanges}
            {dirtyCount > 0 ? ` (${dirtyCount})` : ""}
          </span>
        </Button>
      </div>
    </footer>
  );
}
