<div align="center">

<img src="src/assets/logo.png" width="116" alt="TrueHalo" />

# TrueHalo

**A ~9 MB native AI overlay that answers questions about what is on your screen.**<br/>
Press a hotkey, grab a region or run on-device OCR, and get a fast streaming answer in a floating window — in any app, on macOS, Windows, and Linux.

[![Build](https://github.com/Neksand/TrueHalo/actions/workflows/build.yml/badge.svg)](https://github.com/Neksand/TrueHalo/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/Neksand/TrueHalo?color=ff6b4a&label=release)](https://github.com/Neksand/TrueHalo/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Neksand/TrueHalo/total?color=fbbf24&label=downloads)](https://github.com/Neksand/TrueHalo/releases)
[![Stars](https://img.shields.io/github/stars/Neksand/TrueHalo?style=social)](https://github.com/Neksand/TrueHalo/stargazers)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust)](https://www.rust-lang.org)
[![Size](https://img.shields.io/badge/installer-3.8–8.6%20MB-ff6b4a)](#why-truehalo-is-small)

**[Website](https://neksand.github.io/TrueHalo/)** · **[Download](https://github.com/Neksand/TrueHalo/releases/latest)** · **[Demo](#watch-the-demo)** · **[Features](#features)** · **[Comparison](#truehalo-vs-electron-overlays)** · **[Build](#build-from-source)**

</div>

## Watch the demo

<p align="center">
  <a href="docs/media/truehalo-launch.mp4">
    <img src="docs/media/launch-preview.gif" width="860" alt="TrueHalo reading a code region and answering in the overlay" />
  </a>
</p>

<p align="center">
  <sub>▶ <a href="docs/media/truehalo-launch.mp4"><b>Watch the 37-second launch film</b></a> (1080p, with sound)</sub>
</p>

## Quick install

| Platform | Package | Install |
|---|---|---|
| **macOS 13+** (Apple Silicon) | `TrueHalo-0.5.0-Installer.dmg` (8.6 MB) | [Download from Releases](https://github.com/Neksand/TrueHalo/releases/latest) |
| **Windows 10 2004+ / 11** (x64) | `TrueHalo_0.5.0_x64-setup.exe` (3.8 MB) | [Download from Releases](https://github.com/Neksand/TrueHalo/releases/latest) |
| **Linux** (Ubuntu 22.04+ / Debian 12+ x64) | `.deb` (5.7 MB) · `.AppImage` | [Download from Releases](https://github.com/Neksand/TrueHalo/releases/latest) |
| **Arch Linux** (AUR) | [`truehalo-bin`](https://aur.archlinux.org/packages/truehalo-bin) | `yay -S truehalo-bin` |

> Package manifests for [Homebrew Cask](packaging/homebrew/truehalo.rb) and [Scoop](packaging/scoop/truehalo.json) also live in `packaging/`. Every release includes `SHA256SUMS.txt`.

<details>
<summary><b>macOS first-run notes</b> (Gatekeeper &amp; Screen Recording permission)</summary>

1. Open the DMG and drag **TrueHalo** to **Applications**.
2. Because the build uses a local certificate instead of a paid Apple Developer ID:
   - **macOS 15+:** **System Settings → Privacy & Security → Open Anyway**.
   - **macOS 13–14:** Right-click **TrueHalo.app → Open → Open**.
   - **Or Terminal:** `xattr -dr com.apple.quarantine /Applications/TrueHalo.app`
3. Allow **Screen & System Audio Recording** for TrueHalo and restart the app.

</details>

<details>
<summary><b>Windows first-run notes</b> (SmartScreen &amp; capture exclusion)</summary>

1. Run `TrueHalo_0.5.0_x64-setup.exe` (WebView2 is fetched automatically if missing).
2. If SmartScreen says *"Windows protected your PC"*, click **More info → Run anyway** (no commercial Authenticode certificate yet).
3. Screen-recording exclusion requires Windows 10 2004+ (build 19041+). While enabled, the overlay stays opaque so recordings show the desktop instead of a black box.

</details>

<details>
<summary><b>Linux first-run notes</b> (Portal capture, keyring &amp; optional OCR)</summary>

1. `.deb`: `sudo apt install ./TrueHalo_0.5.0_amd64.deb` · AppImage: `chmod +x TrueHalo_0.5.0_amd64.AppImage && ./TrueHalo_0.5.0_amd64.AppImage`.
2. Screenshots go through `xdg-desktop-portal` (built into GNOME/KDE).
3. API keys use Secret Service (GNOME Keyring / KWallet), falling back to `0600` files in `~/.local/share/truehalo/credentials/`.
4. On-device OCR uses Tesseract when installed (`sudo apt install tesseract-ocr`).

</details>

## What is TrueHalo?

TrueHalo is a lightweight desktop AI overlay for people who work with **documents, code, and translations**. When you need a quick explanation, bug fix, or translation of something on screen, press a hotkey, drag a box around it, and ask — the answer streams into a translucent floating window above any app.

- **On-demand only.** No timers, no background recording, no microphone.
- **Your models, your keys.** OpenRouter, Google Gemini, OpenAI, OpenCode Go — or completely offline with **Ollama / LM Studio**.
- **Privacy by architecture.** API keys stay in the OS credential store and never reach the UI. Zero telemetry, zero accounts.

> **Not a cheating tool.** TrueHalo **must not be used to misrepresent your work** — not in exams, interviews, hiring screens, or any proctored assessment. The project does not support, condone, or facilitate cheating.

## Why TrueHalo is small

Most AI overlays are Electron apps that bundle an entire Chromium browser (200+ MB download, 300–500 MB installed). TrueHalo is built with **Rust and Tauri 2** and reuses your operating system's WebView.

<p align="center">
  <img src="docs/media/size-comparison.svg" width="860" alt="Download size comparison: Typical Electron overlay 200+ MB vs TrueHalo 3.8–8.6 MB" />
</p>

## TrueHalo vs Electron overlays

| | Typical Electron overlay | TrueHalo |
|---|---|---|
| Runtime | bundled Chromium | Tauri 2 (Rust + system WebView) |
| Download | 200+ MB | **3.8 MB EXE · 5.7 MB DEB · 8.6 MB DMG** |
| Installed app | 300–500 MB | **~9 MB** |
| Capture | often continuous | on demand, one hotkey at a time |
| Local OCR | cloud or extra runtime | built-in (Vision / Windows OCR / Tesseract) |
| Audio capture | usually bundled | excluded by design |
| API key storage | config files / `.env` | OS credential store, never in the UI |
| Telemetry | varies | **none** |
| License | varies | **GPL-3.0** |

## Screenshots

<img src="docs/screenshots/main.png" alt="TrueHalo main window with chat" />

| AI providers &amp; models | Transparency &amp; appearance |
|---|---|
| ![Settings — providers](docs/screenshots/settings-providers.png) | ![Settings — transparency](docs/screenshots/settings-transparency.png) |

<p align="center">
  <img src="docs/screenshots/settings-privacy.png" width="820" alt="Settings — screen recording and privacy" />
</p>

## Features

### Ask about anything on screen
- **Region & full-screen capture** (`⌥⇧2` / `⌥⇧3` on macOS, `Alt+Shift+2` / `Alt+Shift+3` on Windows & Linux) — customizable in Settings.
- **Clipboard paste & drag-and-drop** — paste screenshots (`Cmd+V` / `Ctrl+V`) or drop image files straight into the chat.
- **Local JPEG compression** — Retina screenshots drop from 10–20 MB to under 1 MB before upload.
- **On-device OCR text mode** — macOS Vision, Windows OCR, and Linux Tesseract extract text locally with an editable preview. Toggle **Image / Text** per capture.

### Fast, native chat & workflow tools
- **Five providers, one UI** — OpenRouter, Google Gemini (native `systemInstruction`), OpenAI, OpenCode Go, and local servers (Ollama, LM Studio, llama.cpp), with live model catalogs and retry on transient 5xx outages.
- **First-run setup wizard** — pick provider → paste key (or select Ollama) → choose model → start capturing.
- **Assistant Profiles** — reusable system instructions plus attached `.txt`/`.md` files sent with every request.
- **Quick Actions** — built-in one-click prompts (Explain, Summarize, Translate, Fix code, Extract text, What's wrong?) plus custom actions stored locally.
- **Token budget & Usage dashboard** — live token estimate under the input box, oldest-first trimming, per-message estimated cost, and a 7-day chart.
- **History & export** — local SQLite (WAL mode) with text-only search, rename, Markdown/JSON export, text-only history mode, and wipe-on-quit ephemeral mode.
- **Smooth streaming** — `requestAnimationFrame`-batched deltas, memoized Markdown rendering, smart auto-scroll, and instant `Esc` cancel.

### Built to float on top
- **Real transparency** — 5–100% alpha slider with optional native vibrancy / DWM acrylic.
- **Click-through mode** — let mouse clicks pass through the overlay; toggle back via tray or hotkeys.
- **Screen-recording exclusion** — hidden from OBS, Zoom, and QuickTime (`NSWindowSharingNone` on macOS, `WDA_EXCLUDEFROMCAPTURE` on Windows 10 2004+).
- **Menu bar / tray mode** — hide from Dock / taskbar and keep TrueHalo one hotkey away.

## Hotkeys

| macOS | Windows / Linux | Action |
|---|---|---|
| `⌥Space` | `Alt+Space` | Show / hide the overlay |
| `⌥⇧2` | `Alt+Shift+2` | Capture a selected region |
| `⌥⇧3` | `Alt+Shift+3` | Capture the full screen |
| `Esc` | `Esc` | Stop streaming / hide the overlay |
| `⌘V` | `Ctrl+V` | Paste image from clipboard |
| `↵` / `⇧↵` | `Enter` / `Shift+Enter` | Send / newline |

All three global shortcuts can be re-recorded in **Settings → Shortcuts** with automatic conflict rollback.

## How it works

```mermaid
flowchart LR
    A["Hotkey<br/>⌥⇧2 / Alt+Shift+2"] --> B["Hide the overlay"]
    B --> C["Capture one frame"]
    C --> D["Compress + OCR locally<br/>(temp file deleted)"]
    D --> E["Send to your provider<br/>or local Ollama"]
    E --> F["Byte-level SSE stream"]
    F --> G["Memoized Markdown<br/>in the overlay"]
```

## Privacy & security

- **Keys stay in the OS.** macOS Keychain, Windows Credential Manager, or Linux Secret Service (with `0600` file fallback). Keys never reach the WebView or SQLite.
- **Zero telemetry.** Network calls go only to the AI provider you select (or `localhost` for Ollama/LM Studio) and manual update checks against GitHub Releases.
- **Automated audits.** Every push, PR, and release runs `npm audit --omit=dev` and `cargo audit` (0 vulnerabilities). Releases include `SHA256SUMS.txt`.
- Read the full threat model and reporting process in [SECURITY.md](SECURITY.md).

## Troubleshooting

<details>
<summary>Common fixes (macOS, Windows, Linux)</summary>

| Problem | Fix |
|---|---|
| macOS: *"TrueHalo is damaged and can't be opened"* | `xattr -dr com.apple.quarantine /Applications/TrueHalo.app` |
| macOS asks for Screen Recording again after updating | System Settings → Privacy & Security → toggle TrueHalo off/on → restart |
| macOS asks for password when opening Settings | Settings → Privacy → **Fix** (choose **Always Allow** once) |
| Windows: *"Windows protected your PC"* | SmartScreen → **More info → Run anyway** |
| Windows: black box in recordings | Keep **Hide the window from other screen recordings** enabled (requires Win 10 2004+) |
| Linux: OCR says Tesseract not found | Install `tesseract-ocr` (`sudo apt install tesseract-ocr` / `sudo pacman -S tesseract`) |
| Empty model list | Key rejected (401/429) or unreachable local server; check Settings |

**Logs:**
- macOS: `~/Library/Logs/TrueHalo/truehalo.log`
- Windows: `%LOCALAPPDATA%\TrueHalo\logs\truehalo.log`
- Linux: `~/.local/state/truehalo/truehalo.log`

</details>

## Changelog & Roadmap

Latest published release: **v0.5.0** — see full history and unreleased changes in [CHANGELOG.md](CHANGELOG.md).

**Shipped:**
- [x] macOS (arm64), Windows (x64), and Linux (x64 `.deb` / `.AppImage` / AUR)
- [x] Five providers (OpenRouter, Gemini, OpenAI, OpenCode Go, Ollama/local) + setup wizard
- [x] Local OCR on macOS (Vision), Windows (Windows.Media.Ocr), and Linux (Tesseract)
- [x] Clipboard paste, drag-and-drop, Quick Actions, Assistant Profiles, Usage dashboard
- [x] Token budget, ephemeral history, click-through mode, customizable shortcuts
- [x] Streaming & SQLite performance overhaul (pooled HTTP, RAF batching, memoized chat, WAL, text-only JSON search)
- [x] In-house BOM-safe SSE parser & clean `cargo audit` / `npm audit`

**Next:**
- [ ] Apple Developer ID & Windows Authenticode code signing + signed auto-updater
- [ ] Linux Wayland global shortcut portal integration
- [ ] Parallel side-by-side model comparison

## Tech stack

| Layer | Technology |
|---|---|
| Shell | Tauri 2 |
| Backend | Rust, Tokio, reqwest, rusqlite (WAL), custom SSE parser |
| Frontend | React 18, TypeScript, Vite 8, Tailwind CSS |
| Capture | macOS `screencapture` · Windows DPI-aware WinForms · Linux `xdg-desktop-portal` |
| Local OCR | macOS Vision · Windows OCR · Linux Tesseract |
| Credentials | macOS Keychain · Windows Credential Manager · Linux Secret Service |

## Build from source

Requirements: **Node.js 22.13+**, **Rust stable**, and platform toolchains (Xcode CLT on macOS; VS Build Tools on Windows; WebKitGTK 4.1 dev packages on Linux — see [CONTRIBUTING.md](CONTRIBUTING.md)).

```bash
git clone https://github.com/Neksand/TrueHalo.git
cd TrueHalo
npm install

# macOS: create a stable local signing identity so Screen Recording permission persists
npm run sign:setup
npm run app:install

# Windows / Linux release build
npm run tauri build

# Development & verification
npm run tauri dev
npm run build && npm run lint && npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Contributing & License

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
If TrueHalo saves you time, consider giving the repo a ⭐ — it helps others discover it!

GPL-3.0 © TrueHalo contributors. Misuse for cheating in exams, interviews, or proctored assessments is against the purpose of this project.
