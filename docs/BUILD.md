# Build & Distribution Guide

## Prerequisites (Developer Machine Only)

End users on Windows 10/11 x64 do **not** need Node.js, Rust, Python, or FFmpeg installed. To compile TagDeck from source on Windows:

- **Node.js** 20+ (`npm`)
- **Rust** (`stable-x86_64-pc-windows-msvc`)
- **MSVC C++ Build Tools + Windows 11 SDK** (or user-space `xwin` + `LLVM` `lld-link` / `clang-cl` / `llvm-rc`)
- **WebView2 Runtime** (pre-installed on Windows 11 and modern Windows 10; NSIS installer configures `downloadBootstrapper` automatically if absent)

## Development & Verification Commands

```powershell
# Install frontend packages
npm install

# Run TypeScript & ESLint checks
npx tsc --noEmit
npm run lint

# Run frontend unit tests
npm run test -- --run

# Run Rust linter & integration + audio-integrity tests
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml

# Launch live desktop dev window
npm run tauri dev
```

## Production Packaging (Windows x64)

```powershell
npm run tauri build
```

Generated artifacts:
- **Standalone Executable**: `src-tauri/target/release/tagdeck.exe`
- **Windows Installer (NSIS)**: `src-tauri/target/release/bundle/nsis/TagDeck_1.0.0_x64-setup.exe`
- **Portable Distribution**: Package `tagdeck.exe` alongside an empty `portable.marker` file (which stores `settings.json` and backups inside a local `TagDeckData/` folder next to the executable).
