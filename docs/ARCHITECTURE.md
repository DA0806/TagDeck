# TagDeck Architecture

## 1. Local-First, Offline-First Desktop Architecture

TagDeck runs entirely inside a single native desktop process using **Tauri 2**:
- **Frontend (`src/`)**: React 19 + TypeScript + Tailwind CSS v4 + Radix UI primitives + Zustand (`subscribeWithSelector`) + TanStack Table v8 + TanStack Virtual v3.
- **IPC Bridge (`src/services/tauriCommands.ts` ↔ `src-tauri/src/commands/`)**: Direct structured JSON IPC over Tauri's `invoke` channel and event emitter (`waveform://progress`) with zero local HTTP servers, background daemons, or external network dependencies.
- **Native Core (`src-tauri/src/`)**:
  - `metadata/adapters/`: Concrete format-specific mutation adapters (`id3v2_adapter.rs`, `vorbis_adapter.rs`, `mp4_adapter.rs`, `riff_aiff_adapter.rs`, `aac_adts_adapter.rs`). Never downgrades concrete tags into lossy generic `Tag` abstractions.
  - `metadata/writer.rs` & `filesystem/atomic.rs`: Pre-write validation (OS read-only flag, open-handle lock detection, external `mtime` drift check), synchronous release of active player & waveform file handles (`player.release_if_open` + `waveform.cancel_for_path`), optional backup snapshot, sibling `.tmp` write on the same volume, post-write field & protected-frame fingerprint verification, atomic file replacement, and `Drop` temp cleanup guard.
  - `filesystem/scope.rs`: Session path allowlist enforcing that all read/write/rename/artwork/playback/waveform commands only touch files or folders explicitly imported by the user.
  - `audio/`:
    - `timeline.rs`: Canonical unit conversions between `symphonia::core::units::Time`, `std::time::Duration`, PCM frame indices, milliseconds, and duration reconciliation.
    - `decoder.rs`: Unified `OpenedAudioStream` over `std::fs::File` (preserving `MediaSource::byte_len()` for all containers) + `OpusSymphoniaDecoder` (pure-Rust RFC 6716 / RFC 8251 decoder registered into global `CodecRegistry`) with gapless trim/preroll handling and sample-accurate `seek_to_frame`.
    - `player.rs`: Dedicated playback thread driven by `rodio::OutputStream` + `SymphoniaAudioSource` + `SharedPlaybackClock`, computing true sample-frame position with zero drift on pause/resume, paused seeking, post-EOF re-cue seeking, and generation counters (`playbackGeneration`, `seekGeneration`).
    - `waveform/`: Clean-room Rekordbox `club` 3-band progressive analyzer (`filters.rs`, `bands.rs`, `accumulator.rs`, `normalization.rs`, `cache.rs`, `analyzer.rs`, `types.rs`) with bounded memory folding (`MAX_ACCUMULATOR_BINS = 8192`), persistent `<appDataDir>/waveform_cache/` keyed by audio-stream SHA-256 + `(path, size, mtime)` stat alias, and cancellation/lock-release coordination.
    - `integrity.rs`: Packet-level SHA-256 audio stream hashing (`compute_audio_stream_sha256`) excluding container metadata tags.

## 2. Frontend Player & Waveform Architecture (`src/features/player/`)

- `waveform/palettes.ts` & `waveform/renderer.ts`: Faithful Rekordbox `3Band` (`#0054e2` / `#b3680a` / `#f6ebd8`, solid `source-over`) and `RGB` (`#ff0844` / `#00e676` / `#00b0ff`, additive `lighter`) Canvas 2D renderers backed by a two-layer `WaveformStaticCache` (pre-rendered dim + bright canvases) so 60fps playhead & hover redraws only composite clipped bitmaps.
- `waveform/timeline.ts` & `waveform/resampling.ts`: Pixel/fraction/ms conversions, duration reconciliation, and peak-preserving transient downsampling.
- `hooks/useWaveform.ts`: Progressive `"waveform://progress"` event subscriber guarded by `(requestId, trackId)` so rapid track changes discard stale packets cleanly.
- `WaveformCanvas.tsx`: `ResizeObserver` + DPR-aware canvas with pointer-capture scrubbing, single-flight coalesced seeking, cursor timestamp pill tooltip (`MM:SS` / `H:MM:SS`), and keyboard shortcuts (`ArrowLeft`/`ArrowRight` ±5s, `Home`, `End`).
- `TransportBar.tsx`: Native audio playback for all supported formats (including `.opus`), generation-guarded `100ms` authoritative backend polling + `requestAnimationFrame` interpolation strictly while playing, quick `3B`/`RGB` toggle, and WebView `<audio>` Tauri asset-protocol fallback only on `UnsupportedFormat`.

## 3. State Separation

- **Library Session State (`libraryStore.ts`)**: Imported tracks, selection state, search/filter criteria, and session duplicate detection.
- **Pending Draft & Undo/Redo State (`editorStore.ts`)**: All edits remain strictly in memory (`PatchValue::Keep | Set | Clear`) until the user clicks **Save Changes** (`Ctrl+S`), with a 50-step in-memory Undo/Redo stack completely distinct from on-disk backup snapshots.
- **Playback & Waveform State (`playerStore.ts`)**: Isolated store so 60fps playhead interpolation and 100ms transport synchronization never trigger re-renders in the track table or metadata form.
- **Preferences (`settingsStore.ts` + `<appConfigDir>/settings.json`)**: Theme, language (`es`/`en`), key display & storage notations, ID3v2 version policy, backup policy, artwork preset, `waveformColorMode` (`3band` / `rgb`), visible columns, and window geometry (`tauri-plugin-window-state`).
