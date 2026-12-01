# Third-Party Licenses & Dependencies

TagDeck bundles zero external CLI binaries or external runtimes beyond the OS WebView2 runtime. Key open-source dependencies and attributions:

## Rust Core (`src-tauri/Cargo.toml`)
- **Tauri** (`tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-window-state`) — Apache-2.0 / MIT
- **Lofty** (`lofty`) — MIT / Apache-2.0
- **Symphonia** (`symphonia`) — MPL-2.0
- **Rodio** (`rodio`) — MIT / Apache-2.0
- **opus-decoder** (`opus-decoder = "0.1.1"`, pure-Rust RFC 6716 / RFC 8251 decoder, `#![forbid(unsafe_code)]`) — MIT OR Apache-2.0
- **image** (`image`) — MIT / Apache-2.0
- **Serde / Serde JSON** — MIT / Apache-2.0
- **Tokio** — MIT
- **Walkdir / Tempfile / Thiserror / Sha2 / Hex / Base64 / UUID / Parking Lot** — MIT / Apache-2.0

## Frontend (`package.json`)
- **React & React DOM** — MIT
- **Zustand** — MIT
- **TanStack Table & TanStack Virtual** — MIT
- **Radix UI Primitives** — MIT
- **Lucide React** — ISC
- **Sonner** — MIT
- **Tailwind CSS** — MIT
- **Plus Jakarta Sans & JetBrains Mono (`@fontsource-variable/*`)** — OFL-1.1

## Reference Architecture Attribution & Clean-Room Boundary

### Tidal-Extractor (MIT License)
The Rekordbox-style multiband waveform color palettes (`WAVEFORM_PALETTES`), layer composition geometry (`3Band` and `RGB`), progressive multi-band streaming architecture, and hover tooltip design in `src/features/player/waveform/palettes.ts`, `src/features/player/waveform/renderer.ts`, and `src-tauri/src/audio/waveform/` incorporate ideas and color/geometry parameters from **Tidal-Extractor**, reused with express permission from its author under the MIT License:

```text
MIT License

Copyright (c) 2026 Felipe Andrés Cañas Flamenco

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Non-Inclusion of `wavypy` (GPL-3.0)
`wavypy` (`GPL-3.0`) is **not** included, linked, translated, or distributed in TagDeck. All Rust signal-processing code under `src-tauri/src/audio/waveform/` (`filters.rs`, `bands.rs`, `accumulator.rs`, `normalization.rs`) was implemented clean-room from standard mathematical bilinear-transform Butterworth Second-Order Section (SOS) Direct-Form II Transposed equations and steady-state `zi` initialization, and verified externally against mathematical reference vectors.
