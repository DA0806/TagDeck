import { useCallback, useEffect, useRef } from "react";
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
import { Slider, Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/primitives";
import { useTranslation } from "@/i18n/useTranslation";
import { tauriCommands } from "@/services/tauriCommands";
import { useLibraryStore } from "@/stores/libraryStore";
import { useEditorStore } from "@/stores/editorStore";
import { usePlayerStore } from "@/stores/playerStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { formatDurationMs } from "@/utils/formatters";
import type { TrackRecord } from "@/types/track";
import { WaveformCanvas } from "./WaveformCanvas";

interface TransportBarProps {
  onSaveAll: () => void;
  onRegisterPlayTrack: (fn: (track: TrackRecord) => Promise<void>) => void;
  onRegisterTogglePlay: (fn: () => Promise<void>) => void;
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
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore((s) => s.durationMs);
  const mode = usePlayerStore((s) => s.mode);
  const playbackError = usePlayerStore((s) => s.playbackError);
  const waveformPeaks = usePlayerStore((s) => s.waveformPeaks);
  const setPlaybackSnapshot = usePlayerStore((s) => s.setPlaybackSnapshot);
  const setWaveform = usePlayerStore((s) => s.setWaveform);

  const volume = useSettingsStore((s) => s.settings.playerVolume);
  const muted = useSettingsStore((s) => s.settings.playerMuted);
  const updateSettings = useSettingsStore((s) => s.updateSettings);

  const webAudioRef = useRef<HTMLAudioElement | null>(null);
  const blobUrlRef = useRef<string | null>(null);

  const dirtyCount = Object.keys(drafts).length;
  const currentTrack = tracks.find((tr) => tr.id === currentTrackId) ?? null;

  const cleanupWebAudio = useCallback(() => {
    if (webAudioRef.current) {
      webAudioRef.current.pause();
      webAudioRef.current.src = "";
    }
    if (blobUrlRef.current) {
      URL.revokeObjectURL(blobUrlRef.current);
      blobUrlRef.current = null;
    }
  }, []);

  const playTrack = useCallback(
    async (track: TrackRecord) => {
      if (track.status === "corrupted" || track.status === "unsupported") {
        setPlaybackSnapshot({
          currentTrackId: track.id,
          currentPath: track.path,
          isPlaying: false,
          playbackError: t.player.unsupportedPlayback,
        });
        return;
      }

      cleanupWebAudio();
      setPlaybackSnapshot({
        currentTrackId: track.id,
        currentPath: track.path,
        durationMs: track.properties.durationMs,
        positionMs: 0,
        playbackError: null,
      });

      // Load waveform asynchronously
      setWaveform([], true);
      tauriCommands
        .getTrackWaveform(track.path, 160)
        .then((peaks) => setWaveform(peaks, false))
        .catch(() => setWaveform([], false));

      if (track.properties.format === "opus") {
        // Hybrid WebView Blob fallback for Opus (without locking the file on disk!)
        try {
          await tauriCommands.playerStop();
          const payload = await tauriCommands.readAudioBase64(track.path);
          const raw = atob(payload.dataBase64);
          const arr = new Uint8Array(raw.length);
          for (let i = 0; i < raw.length; i += 1) arr[i] = raw.charCodeAt(i);
          const blob = new Blob([arr], { type: payload.mimeType });
          const url = URL.createObjectURL(blob);
          blobUrlRef.current = url;
          const el = webAudioRef.current;
          if (el) {
            el.src = url;
            el.volume = muted ? 0 : volume;
            await el.play();
            setPlaybackSnapshot({
              mode: "webview",
              isPlaying: true,
              playbackError: null,
            });
          }
        } catch {
          setPlaybackSnapshot({
            mode: "none",
            isPlaying: false,
            playbackError: t.player.unsupportedPlayback,
          });
        }
        return;
      }

      try {
        const status = await tauriCommands.playerLoadAndPlay(
          track.id,
          track.path,
          volume,
          muted,
        );
        setPlaybackSnapshot({
          isPlaying: status.isPlaying,
          positionMs: status.positionMs,
          durationMs: status.durationMs || track.properties.durationMs,
          mode: "native",
          playbackError: status.error,
        });
      } catch {
        setPlaybackSnapshot({
          isPlaying: false,
          mode: "none",
          playbackError: t.player.unsupportedPlayback,
        });
      }
    },
    [cleanupWebAudio, muted, setPlaybackSnapshot, setWaveform, t.player.unsupportedPlayback, volume],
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
        setPlaybackSnapshot({ isPlaying: true });
      } else {
        webAudioRef.current.pause();
        setPlaybackSnapshot({ isPlaying: false });
      }
      return;
    }

    if (mode === "native") {
      try {
        const st = await tauriCommands.playerTogglePlayPause();
        setPlaybackSnapshot({
          isPlaying: st.isPlaying,
          positionMs: st.positionMs,
        });
      } catch (err) {
        toast.error(String(err));
      }
      return;
    }

    await playTrack(currentTrack);
  }, [currentTrack, mode, playTrack, setPlaybackSnapshot, tracks]);

  useEffect(() => {
    onRegisterPlayTrack(playTrack);
    onRegisterTogglePlay(togglePlayPause);
  }, [onRegisterPlayTrack, onRegisterTogglePlay, playTrack, togglePlayPause]);

  // Poll native playback progress while playing
  useEffect(() => {
    if (mode !== "native" || !isPlaying) return;
    const timer = window.setInterval(() => {
      tauriCommands
        .playerGetStatus()
        .then((st) => {
          setPlaybackSnapshot({
            isPlaying: st.isPlaying,
            positionMs: st.positionMs,
            durationMs: st.durationMs || durationMs,
          });
        })
        .catch(() => {});
    }, 250);
    return () => window.clearInterval(timer);
  }, [durationMs, isPlaying, mode, setPlaybackSnapshot]);

  const handleStepTrack = (delta: -1 | 1) => {
    if (tracks.length === 0) return;
    const idx = currentTrack
      ? tracks.findIndex((tr) => tr.id === currentTrack.id)
      : 0;
    const nextIdx = (idx + delta + tracks.length) % tracks.length;
    void playTrack(tracks[nextIdx]);
  };

  const handleSeekRatio = (ratio: number) => {
    if (!currentTrack || durationMs <= 0) return;
    const nextMs = Math.round(ratio * durationMs);
    if (mode === "webview" && webAudioRef.current) {
      webAudioRef.current.currentTime = nextMs / 1000;
      setPlaybackSnapshot({ positionMs: nextMs });
      return;
    }
    if (mode === "native") {
      tauriCommands
        .playerSeek(nextMs)
        .then((st) => setPlaybackSnapshot({ positionMs: st.positionMs }))
        .catch(() => {});
    }
  };

  const handleVolumeChange = (nextVol: number, nextMuted: boolean) => {
    void updateSettings({ playerVolume: nextVol, playerMuted: nextMuted });
    if (webAudioRef.current) {
      webAudioRef.current.volume = nextMuted ? 0 : nextVol;
    }
    if (mode === "native") {
      void tauriCommands.playerSetVolume(nextVol, nextMuted);
    }
  };

  const progressRatio = durationMs > 0 ? positionMs / durationMs : 0;

  return (
    <footer className="flex h-14 shrink-0 items-center justify-between gap-3 border-t border-border bg-surface px-3 select-none">
      {/* Hidden WebView audio element for Opus fallback */}
      <audio
        ref={webAudioRef}
        onTimeUpdate={(e) => {
          if (mode === "webview") {
            setPlaybackSnapshot({
              positionMs: Math.round(e.currentTarget.currentTime * 1000),
            });
          }
        }}
        onEnded={() => {
          if (mode === "webview") {
            setPlaybackSnapshot({ isPlaying: false, positionMs: durationMs });
          }
        }}
      />

      {/* Left: Transport Controls & Active Track Info */}
      <div className="flex min-w-[180px] lg:min-w-[220px] max-w-[270px] shrink items-center gap-2">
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
          {playbackError ? (
            <div className="flex items-center gap-1 truncate text-[10px] text-warning">
              <AlertCircle className="size-3 shrink-0" />
              <span className="truncate">{playbackError}</span>
            </div>
          ) : (
            <div className="truncate text-[10px] text-muted-foreground">
              {currentTrack?.metadata.artist || "—"}
            </div>
          )}
        </div>
      </div>

      {/* Center: Interactive Waveform Scrubber + Volume */}
      <div className="flex min-w-0 flex-1 items-center gap-2 lg:gap-3 max-w-2xl">
        <span className="font-mono-tabular text-[11px] text-muted-foreground w-10 text-right shrink-0">
          {formatDurationMs(positionMs)}
        </span>
        <div className="min-w-0 flex-1">
          <WaveformCanvas
            peaks={waveformPeaks}
            progress={progressRatio}
            disabled={!currentTrack || Boolean(playbackError)}
            onSeekRatio={handleSeekRatio}
          />
        </div>
        <span className="font-mono-tabular text-[11px] text-muted-foreground w-10 shrink-0">
          {formatDurationMs(durationMs)}
        </span>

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
