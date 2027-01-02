## TrueHalo v0.5.0

**Release date:** 2027-01-02 · **License:** GPL-3.0-only · **Platforms:** macOS Apple Silicon (arm64) · Windows x64 · Linux x64

This release adds OpenCode Go and Linux Tesseract OCR, fixes Gemini/OpenAI streaming truncation, overhauls frontend and database performance, and clears every RustSec and npm advisory.

### Added

- **OpenCode Go provider** — OpenCode Go subscription endpoint with live model catalog, vision/pricing metadata, session header, and Muse Ember 1.1 default.
- **Linux local OCR** — on-device text recognition via `tesseract` when `tesseract-ocr` is installed.
- **Clipboard paste & drag-and-drop** — paste screenshots (`Cmd+V` / `Ctrl+V`) or drop image files straight onto the overlay.
- **GitHub Pages site, community health & packaging** — landing page at `https://neksand.github.io/TrueHalo/`, Homebrew Cask and Scoop manifests, Code of Conduct, issue/PR templates, and release `SHA256SUMS.txt`.

### Fixed & Changed

- **Streaming truncation fixed** — Gemini and OpenAI-compatible streams now emit `Done` only at `[DONE]` / EOF instead of cutting off when `usage` / `usageMetadata` arrives mid-stream.
- **Gemini native `systemInstruction` & retries** — system/profile instructions use Gemini's native field with retry backoff on transient HTTP 500/502/503/504 outages; default model updated to `gemini-2.5-flash`.
- **Performance overhaul** — shared pooled `reqwest::Client` instances, `React.memo` chat bubbles and Markdown renderer, `requestAnimationFrame`-batched streaming deltas, smart auto-scroll, and SQLite WAL mode with text-only JSON search (skips base64 image blobs).
- **Platform capture fixes** — DPI-aware Windows capture without `CreateGraphics()` GDI leaks; Linux Desktop Portal clean cancellation and UTF-8 `file://` decoding; macOS/OS keychain reads moved off Tokio workers.
- **UX polish** — clickable external Markdown links, floating toasts visible with sidebar closed, global `Esc` shortcut, Enter-to-save & Esc-to-close in Settings, ARIA dialog roles, and catalog caching after onboarding.
- **Expanded model detection** — OpenAI chat/vision filters (`gpt-4.1`, `gpt-5`, `o3`, `o4`) and modern Ollama vision models (`gemma3`, `qwen2.5-vl`, `qwen3-vl`, `llama4`, `pixtral`, `mistral-small3.1`).

### Security

- Replaced `eventsource-stream 0.2.3` (`RUSTSEC-2026-0733`) with an in-house byte-level BOM-safe SSE parser.
- Upgraded `zbus` to `6.12.0` (closing `RUSTSEC-2026-0724`, `RUSTSEC-2026-0740`, `RUSTSEC-2026-0752`), `field-offset` to `0.3.8`, `rusqlite` to `0.44`, and `window-vibrancy` to `0.9`.
- Merged dependency bump #30 (`tokio`, `async-trait`, `uuid`).
- `cargo audit` and `npm audit --omit=dev` both report **0 vulnerabilities**; release workflow now gates publishing on security audits and attaches `SHA256SUMS.txt`.

### Install

- macOS (arm64): `TrueHalo-0.5.0-Installer.dmg`
- Windows (x64): `TrueHalo_0.5.0_x64-setup.exe`
- Linux (x64): `TrueHalo_0.5.0_amd64.deb` or `TrueHalo_0.5.0_amd64.AppImage`
- Arch Linux (AUR): `yay -S truehalo-bin`
