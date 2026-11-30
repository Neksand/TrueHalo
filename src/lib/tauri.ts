import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import {
  CaptureOptions,
  CaptureResponse,
  CompletionRequest,
  MessageRecord,
  ModelInfo,
  ProviderId,
  ScreenCaptureStatus,
  SessionRecord,
  StreamEventPayload,
  TokenUsage,
  UsageSummary,
} from "./types";

/** Tauri rejects with plain strings, so `instanceof Error` alone hides the cause. */
export function errorText(err: unknown, fallback: string): string {
  if (typeof err === "string" && err.trim()) return err;
  if (err instanceof Error && err.message) return err.message;
  return fallback;
}

export const tauriApi = {
  // Keychain auth
  async hasApiKey(provider: ProviderId): Promise<boolean> {
    try {
      return await invoke<boolean>("has_api_key", { provider });
    } catch {
      return false;
    }
  },

  async repairKeychainAccess(): Promise<{
    checked: number;
    repaired: number;
    failed: string[];
    has_any_key: boolean;
  }> {
    return await invoke("repair_keychain_access");
  },

  async saveApiKey(provider: ProviderId, key: string): Promise<void> {
    await invoke("save_api_key", { provider, key });
  },

  async deleteApiKey(provider: ProviderId): Promise<void> {
    await invoke("delete_api_key", { provider });
  },

  // AI Operations
  async listModels(provider: ProviderId): Promise<ModelInfo[]> {
    return await invoke<ModelInfo[]>("list_models", { provider });
  },

  async startStream(request: CompletionRequest): Promise<void> {
    await invoke("start_stream", { request });
  },

  async cancelStream(streamId: string): Promise<boolean> {
    return await invoke<boolean>("cancel_stream", { streamId });
  },

  // Listen to streaming events
  async listenStream(
    streamId: string,
    onDelta: (text: string) => void,
    onDone: (usage?: TokenUsage) => void,
    onError: (err: string) => void
  ): Promise<UnlistenFn> {
    const channel = `stream:${streamId}`;
    return await listen<StreamEventPayload>(channel, (event) => {
      const payload = event.payload;
      if (payload.type === "delta") {
        onDelta(payload.text);
      } else if (payload.type === "done") {
        onDone(payload);
      } else if (payload.type === "error") {
        onError(payload.message);
      }
    });
  },

  // Screen Capture
  async captureScreen(options: CaptureOptions): Promise<CaptureResponse> {
    return await invoke<CaptureResponse>("capture_screen", { options });
  },

  async screenCaptureStatus(): Promise<ScreenCaptureStatus> {
    return await invoke<ScreenCaptureStatus>("screen_capture_status");
  },

  async requestScreenCapturePermission(): Promise<ScreenCaptureStatus> {
    return await invoke<ScreenCaptureStatus>("request_screen_capture_permission");
  },

  async openScreenCaptureSettings(): Promise<void> {
    await invoke("open_screen_capture_settings");
  },

  async restartApp(): Promise<void> {
    await invoke("restart_app");
  },

  // SQLite Storage
  async listSessions(): Promise<SessionRecord[]> {
    return await invoke<SessionRecord[]>("list_sessions");
  },

  async searchSessions(query: string): Promise<SessionRecord[]> {
    return await invoke<SessionRecord[]>("search_sessions", { query });
  },

  async renameSession(sessionId: string, title: string): Promise<void> {
    await invoke("rename_session", { sessionId, title });
  },

  async saveExport(filename: string, content: string): Promise<string> {
    return await invoke<string>("save_export", { filename, content });
  },

  async createSession(
    id: string,
    title: string,
    provider: string,
    model: string
  ): Promise<SessionRecord> {
    return await invoke<SessionRecord>("create_session", { id, title, provider, model });
  },

  async getSessionMessages(sessionId: string): Promise<MessageRecord[]> {
    return await invoke<MessageRecord[]>("get_session_messages", { sessionId });
  },

  async saveMessage(
    id: string,
    sessionId: string,
    role: string,
    contentJson: string,
    usageJson?: string
  ): Promise<void> {
    await invoke("save_message", { id, sessionId, role, contentJson, usageJson });
  },

  async usageSummary(): Promise<UsageSummary> {
    return await invoke<UsageSummary>("usage_summary");
  },

  async deleteSession(sessionId: string): Promise<void> {
    await invoke("delete_session", { sessionId });
  },

  async clearAllHistory(): Promise<void> {
    await invoke("clear_all_history");
  },

  async setPreference(key: string, value: string): Promise<void> {
    await invoke("set_preference", { key, value });
  },

  async getPreference(key: string): Promise<string | null> {
    return await invoke<string | null>("get_preference", { key });
  },

  // Window Management
  async quickHide(): Promise<void> {
    await invoke("quick_hide");
  },

  async showWindow(): Promise<void> {
    await invoke("show_window");
  },

  async setAlwaysOnTop(alwaysOnTop: boolean): Promise<void> {
    await invoke("set_always_on_top", { alwaysOnTop });
  },

  async setVibrancy(enabled: boolean): Promise<boolean> {
    return await invoke<boolean>("set_vibrancy", { enabled });
  },

  async setHideFromDock(hide: boolean): Promise<boolean> {
    return await invoke<boolean>("set_hide_from_dock", { hide });
  },

  async setHideFromTaskbar(hide: boolean): Promise<boolean> {
    return await invoke<boolean>("set_hide_from_taskbar", { hide });
  },

  async setClickThrough(ignore: boolean): Promise<boolean> {
    return await invoke<boolean>("set_click_through", { ignore });
  },

  async appVersion(): Promise<string> {
    const { getVersion } = await import("@tauri-apps/api/app");
    return await getVersion();
  },

  async setScreenRecordingProtection(exclude: boolean): Promise<boolean> {
    return await invoke<boolean>("set_screen_recording_protection", { exclude });
  },

  // System
  async openExternal(url: string): Promise<void> {
    await invoke("open_external", { url });
  },

  async logFrontendError(message: string): Promise<void> {
    await invoke("log_frontend_error", { message });
  },

  async setHotkeys(toggle: string, region: string, fullscreen: string): Promise<void> {
    await invoke("set_hotkeys", { toggle, region, fullscreen });
  },

  // Hotkey events
  async onHotkey(event: string, callback: () => void): Promise<UnlistenFn> {
    return await listen(event, () => callback());
  },
};
