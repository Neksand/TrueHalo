import { tauriApi } from "./tauri";
import { ModelInfo, ProviderId } from "./types";

/** One entry per AI provider; shared by Settings and the setup wizard. */
export interface ProviderInfo {
  id: ProviderId;
  name: string;
  defaultModel: string;
  /** Page where the user creates an API key. */
  keyUrl: string;
  blurb: string;
  recommended?: boolean;
}

export const PROVIDERS: ProviderInfo[] = [
  {
    id: "openrouter",
    name: "OpenRouter",
    defaultModel: "minimax/minimax-m3.1-flash:free",
    keyUrl: "https://openrouter.ai/settings/keys",
    blurb: "One key for hundreds of models, including free ones.",
    recommended: true,
  },
  {
    id: "gemini",
    name: "Google Gemini",
    defaultModel: "gemini-1.5-flash",
    keyUrl: "https://aistudio.google.com/app/apikey",
    blurb: "Fast multimodal models from Google AI Studio.",
  },
  {
    id: "openai",
    name: "OpenAI (ChatGPT)",
    defaultModel: "gpt-4o",
    keyUrl: "https://platform.openai.com/api-keys",
    blurb: "GPT-4o and the rest of the OpenAI family.",
  },
  {
    id: "opencode",
    name: "OpenCode Go",
    defaultModel: "muse-ember-1.1",
    keyUrl: "https://opencode.ai/console",
    blurb: "OpenCode Go subscription models, including Muse Ember 1.1.",
  },
  {
    id: "local",
    name: "Local server",
    defaultModel: "",
    keyUrl: "",
    blurb: "Ollama, LM Studio or any OpenAI-compatible server. No key needed.",
  },
];

/** Cached model catalog for a provider (no Keychain access, so no OS prompt). */
export async function readCatalog(provider: ProviderId): Promise<ModelInfo[] | null> {
  try {
    const raw = await tauriApi.getPreference(`catalog:${provider}`);
    return raw ? (JSON.parse(raw) as ModelInfo[]) : null;
  } catch {
    return null;
  }
}

export async function writeCatalog(provider: ProviderId, models: ModelInfo[]): Promise<void> {
  await tauriApi.setPreference(`catalog:${provider}`, JSON.stringify(models));
}
