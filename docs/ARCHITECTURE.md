# TagDeck Architecture

## 1. Local-First, Offline-First Desktop Architecture

TagDeck runs entirely inside a single native desktop process using **Tauri 2**:
- **Frontend (`src/`)**: React 19 + TypeScript + Tailwind CSS v4 + Radix UI primitives + Zustand (`subscribeWithSelector`) + TanStack Table v8 + TanStack Virtual v3.
- **IPC Bridge (`src/services/tauriCommands.ts` ↔ `src-tauri/src/commands/`)**: Direct structured JSON IPC over Tauri's `invoke` channel with zero local HTTP servers, background daemons, or external network dependencies.
- **Native Core (`src-tauri/src/`)**:
  - `metadata/adapters/`: Concrete format-specific mutation adapters (`id3v2_adapter.rs`, `vorbis_adapter.rs`, `mp4_adapter.rs`, `riff_aiff_adapter.rs`, `aac_adts_adapter.rs`). Never downgrades concrete tags into lossy generic `Tag` abstractions.
  - `metadata/writer.rs` & `filesystem/atomic.rs`: Pre-write validation (OS read-only flag, open-handle lock detection, external `mtime` drift check), automatic audio player handle release, optional backup snapshot, sibling `.tmp` write on the same volume, post-write field & protected-frame fingerprint verification, atomic file replacement, and `Drop` temp cleanup guard.
  - `filesystem/scope.rs`: Session path allowlist enforcing that all read/write/rename/artwork/playback commands only touch files or folders explicitly imported by the user.
  - `audio/`: Native `rodio` + `symphonia` playback thread (`player.rs`), downsampled waveform envelope extraction (`waveform.rs`), and packet-level SHA-256 audio integrity hashing (`integrity.rs`) used in automated verification tests.

## 2. State Separation

- **Library Session State (`libraryStore.ts`)**: Imported tracks, selection state, search/filter criteria, and session duplicate detection.
- **Pending Draft & Undo/Redo State (`editorStore.ts`)**: All edits remain strictly in memory (`PatchValue::Keep | Set | Clear`) until the user clicks **Save Changes** (`Ctrl+S`), with a 50-step in-memory Undo/Redo stack completely distinct from on-disk backup snapshots.
- **Playback State (`playerStore.ts`)**: Isolated store so 250ms transport position updates never trigger re-renders in the track table or metadata form.
- **Preferences (`settingsStore.ts` + `<appConfigDir>/settings.json`)**: Theme, language (`es`/`en`), key display & storage notations, ID3v2 version policy, backup policy, artwork preset, visible columns, and window geometry (`tauri-plugin-window-state`).
