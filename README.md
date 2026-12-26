# BitStem

Cross-platform **vocal & stem separator** powered by **BitChord's local SCNet AI model** (`stems_scnet_q8.onnx`, 4-stem: Vocals, Drums, Bass, Other) and **BitChord's YouTube InnerTube search & windowed downloader**.

Built with a **native Rust core** (`bitstem_core`) and a **Modern Dark Studio Flutter UI** targeting **Linux, Windows, macOS, Android, and iOS**.

## Features

- **Local AI Stem Separation (SCNet ONNX)**
  - Uses BitChord's quantized `stems_scnet_q8.onnx` (~26.8 MB, SHA-256 verified).
  - Auto-detects an existing BitChord desktop cache (`~/.local/share/bitchord/karaoke-models/scnet-v1/` or `%LOCALAPPDATA%\bitchord\karaoke-models\scnet-v1\`) to avoid re-downloading.
  - On-demand download with progress bar & SHA-256 verification for 100% offline use thereafter.
- **2-Stem & 4-Stem Modes**
  - Default **2-Stem**: Vocals + Instrumental (`Drums + Bass + Other`).
  - Optional toggle **4-Stem**: Vocals, Drums, Bass, Other (zero extra inference cost).
- **Audio Input Sources**
  - Local audio files (MP3, WAV, FLAC, M4A/AAC, OGG/Vorbis, WebM/Opus) decoded in pure Rust via `symphonia` and resampled to 44.1 kHz stereo via `rubato`.
  - YouTube / YouTube Music URL paste (`watch?v=`, `youtu.be/`, `music.youtube.com`, `shorts/`, or raw 11-char ID).
  - Built-in YouTube Music search (`WEB_REMIX` InnerTube) ported from BitChord.
  - Windowed `Range`-chunked downloader with resume support (`.part`) and multi-client fallback (`ANDROID_VR`, `IOS`, `ANDROID_MUSIC`, `WEB_REMIX`, `TVHTML5`).
- **Queue & Interactive Stem Mixer**
  - Sequential multi-track processing queue with per-stage progress (`Queued → Downloading → Decoding → Separating → Done`).
  - Interactive waveform scrubber, Play/Pause, Mute (`M`), Solo (`S`), and volume slider per stem.
  - Export **Individual Stems** or **Current Custom Mix** to **WAV**, **FLAC**, or **MP3** (MP3 optional feature flag).
- **GitHub Actions CI/CD**
  - Full CI matrix (`ci.yml`): Rust `fmt`, `clippy`, `test`; Flutter `analyze`, `test`; Linux, Windows, macOS, and Android build checks.
  - Automated multi-platform releases (`release.yml`) on `v*` tags.

## Repository Layout

```text
BitStem/
├── .github/workflows/
│   ├── ci.yml          # PR/push checks & multi-platform build matrix
│   └── release.yml     # Tagged releases (Linux, Windows, macOS, Android, iOS)
├── rust/
│   ├── Cargo.toml
│   └── crates/
│       ├── bitstem_core/   # Core DSP, SCNet ONNX, InnerTube downloader, mixer, FFI
│       └── bitstem_cli/    # Standalone CLI runner for smoke testing & headless separation
├── app/                # Flutter multiplatform UI (Modern Dark Studio)
└── scripts/
    └── build_rust.sh   # Helper to compile libbitstem_core for host & mobile targets
```

## Quick Start

### Rust Core & CLI

```bash
cd rust
cargo test --workspace
cargo run -p bitstem_cli -- separate path/to/song.mp3 --out ./output
```

### Flutter App

```bash
cd app
flutter pub get
flutter analyze
flutter test
flutter run
```

> **Note:** Platform runner folders (`android/`, `ios/`, `linux/`, `windows/`, `macos/`) are generated automatically in CI via:
> ```bash
> flutter create . --project-name bitstem --org com.bitchord
> ```
> You can run the same command locally once Flutter is installed.

### Building `libbitstem_core`

```bash
./scripts/build_rust.sh host
```

## GitHub Actions & Release Setup

1. Create a GitHub repository (e.g. `BitStem`) and push `main`:
   ```bash
   git remote add origin https://github.com/<your-user>/BitStem.git
   git push -u origin main
   ```
2. Every push and pull request runs `.github/workflows/ci.yml`.
3. To publish a release across Linux, Windows, macOS, Android APK, and unsigned iOS IPA:
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```

## Model Attribution

SCNet model (`stems_scnet_q8.onnx`) is sourced from BitChord's `v1.11` release:
- URL: `https://github.com/kushagrasinghx/BitChord/releases/download/v1.11/model_stems_scnet_q8.onnx`
- Size: `26,844,182` bytes
- SHA-256: `2b7ea1b451dc18a4c51d25ffbd4e4b3d4570bd9a1798425ba421f05b29abede5`

## License

MIT
