# TrueHalo Architecture Document

TrueHalo is a fast, privacy-first AI companion and screen overlay for macOS, Windows, and Linux. It integrates five provider options (OpenRouter, Google Gemini, OpenAI, OpenCode Go, and local OpenAI-compatible servers such as Ollama/LM Studio), OS credential storage, on-demand screen capture, and on-device OCR. Platform-specific code lives behind small modules so the React UI and Rust streaming core stay shared.

---

## 1. Directory Structure

```
TrueHalo/
├── src/                                  # React 18 + TypeScript + Tailwind CSS Frontend
│   ├── assets/                           # Branding icon (logo.png)
│   ├── components/
│   │   ├── ErrorBoundary.tsx             # Crash fallback + native log reporter
│   │   └── markdown/MarkdownRenderer.tsx # Memoized safe GFM renderer + external link bridge
│   ├── features/
│   │   ├── capture/PermissionModal.tsx   # Screen recording permission flow
│   │   ├── chat/ChatView.tsx             # Memoized bubbles, RAF streaming, paste/drop, history
│   │   ├── onboarding/OnboardingWizard.tsx # First-run setup wizard (caches catalog)
│   │   └── providers/ProviderSettingsModal.tsx # Providers, Usage, Appearance, Hotkeys, Actions, Profiles, Privacy
│   ├── lib/
│   │   ├── hotkeys.ts (+ .test.ts)       # Platform-aware shortcut formatting
│   │   ├── pricing.ts (+ .test.ts)       # Cost calculation, token estimates & budget trimming
│   │   ├── profiles.ts (+ .test.ts)      # Assistant profiles parsing & context builder
│   │   ├── providers.ts                  # Shared provider metadata & catalog cache
│   │   ├── quickActions.ts (+ .test.ts)  # Built-in & custom quick actions
│   │   ├── tauri.ts                      # Typed Tauri IPC bridge
│   │   ├── types.ts                      # Shared domain types
│   │   └── updater.ts (+ .test.ts)       # GitHub release update checker
│   ├── styles/index.css                  # Tailwind tokens & translucent backdrop CSS
│   ├── App.tsx                           # Root orchestrator & preference hydration
│   └── main.tsx                          # DOM mount
├── src-tauri/                            # Rust & Tauri 2 Native Backend
│   ├── src/
│   │   ├── main.rs                       # Binary entrypoint
│   │   ├── lib.rs                        # App builder, tray, logging, geometry persistence
│   │   ├── app_state.rs                  # Active stream cancellation registry & DB handle
│   │   ├── hotkeys.rs                    # Global shortcut registration & validation
│   │   ├── macos.rs                      # Minimal Objective-C runtime helpers
│   │   ├── overlay.rs                    # Safe show/hide/visibility across platforms
│   │   ├── ocr.rs                        # On-device OCR (macOS Vision, Windows OCR, Linux Tesseract)
│   │   ├── ai/
│   │   │   ├── mod.rs                    # Provider factory, pooled HTTP clients, error formatter
│   │   │   ├── provider.rs               # AiProvider trait
│   │   │   ├── types.rs                  # Common provider/message/event types
│   │   │   ├── sse.rs                    # Incremental byte-level SSE parser (UTF-8 & BOM safe)
│   │   │   ├── openai_compat.rs          # OpenAI, OpenRouter, OpenCode Go & local servers
│   │   │   └── gemini.rs                 # Google Gemini client (native systemInstruction + retry)
│   │   ├── auth/
│   │   │   ├── mod.rs                    # Shared keyring error/repair helpers
│   │   │   ├── keychain.rs               # macOS Security.framework Keychain
│   │   │   ├── windows_store.rs          # Windows Credential Manager
│   │   │   └── linux_store.rs            # Linux Secret Service + 0600 file fallback
│   │   ├── capture/
│   │   │   ├── mod.rs                    # Orchestration + downscale/JPEG compression
│   │   │   ├── macos.rs                  # /usr/sbin/screencapture
│   │   │   ├── windows.rs                # DPI-aware PowerShell + WinForms capture
│   │   │   ├── linux.rs                  # xdg-desktop-portal (ashpd) + UTF-8 URI decode
│   │   │   └── permission.rs             # macOS TCC preflight/request FFI
│   │   ├── storage/db.rs                 # SQLite (WAL, foreign_keys, text-only JSON search, usage)
│   │   └── commands/                     # Typed Tauri IPC command modules
│   ├── icons/                            # App icons (icns, ico, png)
│   ├── Cargo.toml                        # Rust dependencies & crate metadata
│   ├── tauri.conf.json                   # Tauri 2 config
│   └── tauri.windows.conf.json           # Windows overrides (NSIS, frameless window)
├── packaging/
│   ├── aur/                              # Arch Linux AUR (truehalo-bin)
│   ├── homebrew/truehalo.rb              # macOS Homebrew Cask manifest
│   └── scoop/truehalo.json               # Windows Scoop manifest
├── site/                                 # Standalone GitHub Pages landing site + SEO files
├── scripts/                              # build.sh, setup-signing.sh
└── docs/                                 # Architecture, media, screenshots, social preview
```

---

## 2. Core Concepts

### Provider Abstraction & Pooled Streaming (`src-tauri/src/ai/`)
- All providers implement `AiProvider` (`list_models`, `stream`).
- OpenAI, OpenRouter, OpenCode Go, and local servers share `OpenAiCompatProvider`, parameterized by `CompatKind`.
- Gemini uses native `systemInstruction` for system/profile prompts, sends keys in `x-goog-api-key`, retries transient `500/502/503/504` responses (up to 3 attempts), and waits for stream EOF before emitting `Done` (since Gemini attaches `usageMetadata` to every chunk).
- Shared `OnceLock<reqwest::Client>` pools (`cloud_http_client`, `local_http_client`) avoid recreating TLS clients per request and enforce inactivity timeouts (`120 s` cloud / `300 s` local).
- `sse.rs` parses Server-Sent Events directly from raw byte chunks, safely stripping leading UTF-8 BOMs and handling split multi-byte characters without external `eventsource-stream` dependencies.

### Cancellation Architecture
Every stream gets a UUID `stream_id` registered in `AppState`. Cancelling via `Stop` or `Esc` signals the `oneshot::Sender<()>`, aborting the HTTP stream immediately. On the frontend, `ChatView` batches streaming deltas via `requestAnimationFrame`, renders earlier messages through `React.memo`, and flushes/cleans listeners cleanly on completion, error, or failure.

### Zero-Exposure Credential Storage
API keys are written to and read from OS credential stores inside `tokio::task::spawn_blocking` so prompts never block Tokio workers or the UI thread. Only `has_api_key` booleans cross back to the webview.

### Screen Capture & On-Device OCR
- Captures hide the overlay first, compress raw PNGs to downscaled JPEGs in memory, and immediately delete temporary files.
- **macOS**: `CGPreflightScreenCaptureAccess` / `CGRequestScreenCaptureAccess` + `/usr/sbin/screencapture` + Vision OCR via JXA.
- **Windows**: DPI-aware PowerShell + WinForms region picker (drawing on `$e.Graphics` to avoid GDI leaks) + `Windows.Media.Ocr`.
- **Linux**: `xdg-desktop-portal` (`ashpd`) with clean cancel detection and UTF-8 `file://` decoding + `tesseract` CLI OCR when installed.

### Storage (`src-tauri/src/storage/db.rs`)
- SQLite runs with `journal_mode = WAL`, `synchronous = NORMAL`, `foreign_keys = ON`, and `busy_timeout = 5000`, recovering cleanly from poisoned mutexes.
- `search_sessions` queries session titles and JSON `text` parts via `json_each` so searches never scan base64 image payloads.
- Window geometry updates are captured into atomics on the main thread and flushed by a background thread every `1.2 s`.

### Window Transparency, Stealth & Lifecycle
- `.app-backdrop` maps `--window-opacity` 1:1 to alpha (`5–100%`), with opt-in native vibrancy/acrylic.
- Screen-recording protection uses `NSWindowSharingNone` (macOS) and `WDA_EXCLUDEFROMCAPTURE` (Windows 10 2004+, forcing opaque composition to prevent black-box capture holes).
- Hiding on macOS calls `NSApp hide:` on the main thread with automatic/sudden termination disabled so the menu-bar process survives cleanly.
