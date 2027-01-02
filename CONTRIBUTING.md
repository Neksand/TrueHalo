# Contributing to TrueHalo

Thanks for taking the time to contribute!

## Before you start

- **Bugs / features**: open an issue using the [issue templates](https://github.com/Neksand/TrueHalo/issues/new/choose) for anything larger than a small fix.
- **Questions / ideas**: start a thread in [GitHub Discussions](https://github.com/Neksand/TrueHalo/discussions).
- **Security**: do **not** open a public issue for vulnerabilities — see [SECURITY.md](SECURITY.md).
- By participating you agree to follow our [Code of Conduct](CODE_OF_CONDUCT.md) and license your contributions under [GPL-3.0](LICENSE).

## Development setup

```bash
git clone https://github.com/Neksand/TrueHalo.git
cd TrueHalo
npm install
npm run tauri dev
```

Requirements:
- **Node.js 22.13+** and **Rust stable**
- **macOS 13+**: Xcode Command Line Tools (`xcode-select --install`)
- **Windows 10 2004+ / 11**: Visual Studio Build Tools (C++ workload) + Rust MSVC toolchain
- **Linux x64**: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`, `libxdo-dev`, `patchelf`, `libclang-dev`, `libxcb1-dev`, `libxrandr-dev`, `libdbus-1-dev` (optional: `tesseract-ocr` for local OCR)

> Signing matters on macOS. `npm run tauri dev` produces an unsigned binary, and macOS will not
> remember Screen Recording permission for it. To test the capture pipeline, build a signed app with
> `npm run app:install`.

## Project layout

| Path | What lives there |
|---|---|
| `src/` | React UI (chat, settings, onboarding, permissions, markdown) |
| `src/lib/` | Typed IPC bridge, provider catalog, pricing, profiles, quick actions, updater, tests |
| `src-tauri/src/ai/` | Provider clients, shared pooled HTTP clients, and byte-level SSE parser |
| `src-tauri/src/capture/` | Screen capture (macOS / Windows / Linux), compression, permissions |
| `src-tauri/src/ocr.rs` | On-device OCR (macOS Vision, Windows OCR, Linux Tesseract) |
| `src-tauri/src/auth/` | OS credential stores (Keychain, Credential Manager, Secret Service + file fallback) |
| `src-tauri/src/storage/` | Local SQLite database (WAL mode, history, preferences, usage stats) |
| `src-tauri/src/commands/` | IPC commands exposed to the UI |
| `src-tauri/src/overlay.rs` | Overlay show/hide/visibility across platforms |
| `packaging/` | AUR, Homebrew Cask, and Scoop manifests |
| `site/` | GitHub Pages landing site |
| `scripts/` | Build, signing, and packaging scripts |
| `docs/` | Architecture notes, screenshots, demo media, and social preview |

## Rules of the road

1. **AppKit is main-thread only.** Never call AppKit from a worker thread; use
   `overlay::*` helpers or `run_on_main_thread`.
2. **Secrets never leave Rust.** Do not return API keys to the webview or write them to SQLite.
3. **No background capture.** Screenshots happen only after an explicit user action.
4. **Keep the UI English-only.** No localized strings in the interface.
5. **No telemetry**, analytics, or third-party trackers.

## Checks before a pull request

```bash
npm run build                                                # tsc + vite
npm run lint                                                 # ESLint
npm test                                                     # Vitest
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check    # Rust formatting
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml              # Rust unit tests
```

## Commits and pull requests

- Small, focused commits with conventional or imperative subjects (`fix(ai): ...`, `feat: ...`).
- Describe *what* changed and *why*; screenshots help for UI changes.
- One logical change per pull request.

## Release checklist (maintainers)

1. Bump `version` in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Update `CHANGELOG.md` and `RELEASE_NOTES.md`.
3. Commit and push `vX.Y.Z` tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.
4. GitHub Actions builds macOS, Windows, and Linux artifacts, runs `npm audit` and `cargo audit`, generates `SHA256SUMS.txt`, and publishes the GitHub Release automatically.
5. Update checksums in `packaging/aur`, `packaging/homebrew/truehalo.rb`, and `packaging/scoop/truehalo.json`.
