# TagDeck — Professional DJ Metadata Editor

**TagDeck** is a local-first, offline-first desktop application built with **Tauri 2**, **Rust**, and **React + TypeScript** for inspecting, editing, organizing, and safely writing music file metadata prior to importing into **Rekordbox**, **Serato DJ Pro**, **Traktor**, **VirtualDJ**, and **Mixxx**.

## Key Capabilities

- **Zero Audio Re-Encoding / Bit-Exact Stream Preservation**: Reads and modifies metadata containers directly via concrete format adapters (`lofty`) while leaving audio frames and chunks untouched.
- **DJ-Safe Tag Preservation**: Preserves proprietary DJ analysis data (`Serato Markers2`, `Serato BeatGrid`, `Serato Autotags`, Traktor `PRIV`, `UFID`, `ReplayGain`, Apple `iTunNORM`, and `POPM` play counts) without overwriting or stripping unknown frames.
- **Supported Formats**: MP3 (ID3v2.3 / ID3v2.4), FLAC, WAV (ID3v2 + RIFF INFO sync), AIFF / AIF, M4A / MP4 (AAC & ALAC), OGG Vorbis, Opus, and read-only inspection for raw ADTS AAC.
- **Harmonic Key & Tempo Tools**: Bidirectional 24-key converter (`Traditional` ↔ `Camelot` ↔ `Open Key`) with independent display and file storage formats, plus `×2`, `÷2`, and `Tap BPM`.
- **Artwork Studio**: View multi-picture tags, import/drop/paste covers, apply across selections, and opt-in 1:1 center square crop, presets (`500×500`, `1000×1000`, `1400×1400`, `3000×3000`), JPEG compression, and PNG ↔ JPEG conversion.
- **Safe Batch Editing & Atomic Writes**: `Mixed Values` detection with explicit `Keep` / `Replace` / `Clear`, live diff previews for Find & Replace, Trim & Case, Strip Tags, Filename ↔ Metadata patterns, sibling temp-file atomic writes, post-write verification, and local snapshot backups.
- **Integrated Hybrid Audio Player**: Native Rust playback (`rodio` + `symphonia`) plus WebView Blob playback for `.opus`, interactive waveform scrubber, and automatic file-handle release when saving an active track.

## Project Documentation

- [Architecture Guide](docs/ARCHITECTURE.md)
- [Format & DJ Software Compatibility Matrix](docs/COMPATIBILITY_MATRIX.md)
- [Build & Packaging Instructions](docs/BUILD.md)
- [Third-Party Licenses](docs/THIRD_PARTY_LICENSES.md)
