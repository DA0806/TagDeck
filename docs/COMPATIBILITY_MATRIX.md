# Format & DJ Software Compatibility Matrix

## 1. Container & Tag Format Mapping

| Field Category | MP3 / AIFF (ID3v2) | WAV (ID3v2 + RIFF INFO) | FLAC / OGG / Opus (Vorbis Comments) | M4A / ALAC (MP4 `ilst`) | Raw `.aac` (ADTS) |
|---|---|---|---|---|---|
| **Title / Artist / Album** | `TIT2`, `TPE1`, `TALB` | ID3v2 + `INAM`/`IART`/`IPRD` | `TITLE`, `ARTIST`, `ALBUM` | `©nam`, `©ART`, `©alb` | Read-only |
| **Genre / Year / Track #** | `TCON`, `TDRC`/`TYER`, `TRCK` | ID3v2 + `IGNR`/`ICRD`/`ITRK` | `GENRE`, `DATE`, `TRACKNUMBER` | `©gen`, `©day`, `trkn` | Read-only |
| **Comments** | `COMM` (empty desc) | ID3v2 + `ICMT` | `COMMENT` | `©cmt` | Read-only |
| **BPM** | `TBPM` (decimal/int) | ID3v2 `TBPM` | `BPM` (decimal/int) | `tmpo` (integer rounded) | Read-only |
| **Musical Key** | `TKEY` | ID3v2 `TKEY` | `INITIALKEY` | `----:com.apple.iTunes:initialkey` | Read-only |
| **Record Label / Publisher** | `TPUB` (shared) | ID3v2 `TPUB` | `LABEL`, `PUBLISHER` | `----:...:LABEL`, `PUBLISHER` | Read-only |
| **Mix / Version / Catalog #** | `TXXX:MIXNAME`, `TXXX:VERSION`, `TXXX:CATALOGNUMBER` | ID3v2 `TXXX:*` | `MIXNAME`, `VERSION`, `CATALOGNUMBER` | `----:com.apple.iTunes:*` | Read-only |
| **Energy / Mood / DJ Tags** | `TXXX:ENERGYLEVEL`, `TMOO`, `TXXX:DJTAGS` | ID3v2 `TXXX:*` / `TMOO` | `ENERGYLEVEL`, `MOOD`, `DJTAGS` | `----:com.apple.iTunes:*` | Read-only |
| **Rating (1–5 Stars)** | `POPM` (`1/64/128/196/255`, preserves counter) | ID3v2 `POPM` | `RATING` (`20..100`) | `----:...:RATING` (`20..100`) | Read-only |
| **Lyrics / Synced Lyrics** | `USLT` / `SYLT` | ID3v2 `USLT` / `SYLT` | `LYRICS` / `SYNCEDLYRICS` | `©lyr` / `----:...:SYNCEDLYRICS` | Read-only |
| **Artwork** | `APIC` (multi-picture) | ID3v2 `APIC` | FLAC `PICTURE` / `METADATA_BLOCK_PICTURE` | `covr` | Unsupported |

## 2. DJ Software Behavior & Safeguards

1. **Rekordbox**: Reads `TIT2`, `TPE1`, `TALB`, `TCON`, `TBPM`, `TKEY`, `TPUB`, `COMM`, `APIC`, Vorbis Comments, and MP4 `ilst`/`initialkey` on import or *Reload Tags*. Cue points, loops, and beatgrids live in Rekordbox's own database (`master.db` / XML); TagDeck never alters Rekordbox databases. Warning: renaming audio files on disk breaks Rekordbox track paths until relocated.
2. **Serato DJ Pro**: Stores cue points, beatgrids, and overview waveforms inside `GEOB` ID3v2 frames (`Serato Markers_`, `Serato Markers2`, `Serato BeatGrid`, `Serato Overview`, `Serato Autotags`), Vorbis `SERATO_*`, and MP4 `----:com.serato.dj:*` atoms. TagDeck flags all Serato frames as **Protected** and verifies their SHA-256 fingerprint before and after every write.
3. **Traktor Pro**: Reads `TKEY`/`INITIALKEY`, `TBPM`, `TPUB`, `POPM` ratings, and `COMM`. Stores cue points/stripe data in `PRIV:TRAKTOR4` or `GEOB` frames, which TagDeck marks **Protected** and preserves untouched.
4. **VirtualDJ & Mixxx**: Read standard ID3v2 (`TKEY`, `TBPM`, `TIT2`, `TPE1`, `TALB`, `TPUB`, `COMM`, `POPM`), Vorbis Comments (`INITIALKEY`, `BPM`, `LABEL`), and MP4 tags. Both keep cue/grid databases externally, so renaming files requires relocating tracks inside the DJ software.
5. **ID3v2.3 vs ID3v2.4**: Legacy Pioneer CDJs and older hardware players reliably read **ID3v2.3** (`UTF-16`), while modern desktop apps support **ID3v2.4** (`UTF-8`). TagDeck preserves each file's existing ID3v2 version by default and lets you convert explicitly in **Properties** or configure a default in **Settings**.
