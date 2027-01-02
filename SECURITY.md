# TrueHalo Security Architecture & Vulnerability Reporting

TrueHalo is built following least privilege, zero-exposure credential storage, and strict platform compliance.

---

## Reporting a Vulnerability

Please do **not** open a public GitHub issue for security vulnerabilities.

Instead, report issues privately via
**[GitHub Private Security Advisories](https://github.com/Neksand/TrueHalo/security/advisories/new)**.
Include:

- TrueHalo version and operating system
- Steps to reproduce or proof of concept
- Potential impact

We will acknowledge reports and coordinate a fix before public disclosure.

---

## 1. Threat Model & Security Posture

| Surface | Defense & Design Decision |
|---|---|
| **API Keys & Credentials** | Stored strictly in the **system credential store** — macOS Keychain (`Security.framework`, `SecGenericPassword`), Windows Credential Manager (`keyring`), and Linux Secret Service (with a `0600` file fallback under `~/.local/share/truehalo/credentials/` when no keyring daemon runs). Keys are **never** persisted to plaintext config files, `.env`, SQLite databases, frontend storage, or debug logs. |
| **Frontend IPC** | Tauri 2 IPC commands do not return secret keys to the webview. Commands only expose boolean status checks (`has_api_key`) and credential lifecycle triggers (`save_api_key`, `delete_api_key`). Key reads execute on blocking worker threads and validate against control characters before sending HTTP headers. |
| **Content Security Policy (CSP)** | Restricts script execution to `'self'`, prevents inline script injections, and routes external links through `open_external`, which accepts `https://` URLs only. |
| **Markdown / Model Outputs** | Markdown rendering sanitizes HTML tags. Model output text is rendered as React text nodes and safe components — no `dangerouslySetInnerHTML`. |
| **Network Traffic** | Direct outbound HTTPS/TLS connections only to the provider you select (`openrouter.ai`, `generativelanguage.googleapis.com`, `api.openai.com`, `opencode.ai`, or your configured local server endpoint). Windows builds trust the native OS certificate store alongside bundled roots. Gemini API keys are passed in the `x-goog-api-key` header, never in the URL. |
| **Screen Capture & Privacy** | Strictly on-demand — no background recording, timers, or microphone access. Screenshots are captured only after hiding the overlay, compressed in memory, and temporary files are deleted immediately. Local OCR runs entirely on-device (macOS Vision, Windows OCR, Linux Tesseract). |
| **Screen Recording Permission (TCC)** | Requested through Apple's CoreGraphics APIs (`CGPreflightScreenCaptureAccess` / `CGRequestScreenCaptureAccess`). The system prompt is shown at most once per run. |
| **Code Signing** | Local macOS builds are signed with a stable certificate (`TrueHalo Local Dev`) and verified with `codesign --verify --deep --strict`. Releases publish `SHA256SUMS.txt` alongside all installers. |
| **Supply-Chain Audits** | Every push, pull request, and release runs production `npm audit` and `cargo audit`; releases are blocked unless audits pass. |
| **Window Privacy** | Uses official platform APIs (`NSWindowSharingNone` on macOS, `WDA_EXCLUDEFROMCAPTURE` on Windows 10 2004+). |

---

## 2. Stored Data

- **System credential store**:
  - Service: `com.truehalo.desktop`
  - Accounts: `provider:openrouter`, `provider:gemini`, `provider:openai`, `provider:opencode` (`local` requires no API key)
  - **macOS ACL hygiene**: `save_credential` deletes and re-creates items so they bind to the current signing certificate; `has_credential` requests attributes only (`kSecReturnAttributes`), avoiding unnecessary password prompts.
- **Local SQLite database** (WAL mode, `foreign_keys = ON`):
  - Active provider / model choices and cached model catalog metadata (no API keys).
  - Window opacity, vibrancy, stealth, capture compression, hotkey bindings, token budget, quick actions, and assistant profiles.
  - Window position and size (physical pixels).
  - Chat history (supports text-only mode and ephemeral wipe-on-quit).

---

## 3. Network Flow Architecture

```
+-------------------------------------------------------------+
|                      React Webview                          |
|  - UI / Memoized Markdown Renderer                          |
|  - No API keys in memory                                    |
+------------------------------+------------------------------+
                               | Typed IPC (invoke/listen)
                               v
+-------------------------------------------------------------+
|                    Tauri 2 Rust Backend                     |
|  - AppState / Stream Registry / Pooled HTTP Clients         |
|  - Reads OS credential store on blocking thread             |
|  - Byte-level SSE streaming parser                          |
+------------------------------+------------------------------+
                               | TLS / HTTPS (or localhost)
                               v
              +----------------------------------+
              | Selected AI Provider             |
              | - OpenRouter                     |
              | - Google Gemini                  |
              | - OpenAI                         |
              | - OpenCode Go                    |
              | - Local (Ollama / LM Studio)     |
              +----------------------------------+
```
