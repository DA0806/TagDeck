import { create } from "zustand";
import { subscribeWithSelector } from "zustand/middleware";
import type {
  AppSettings,
  FormatCapabilityMatrix,
  TableColumnId,
} from "@/types/settings";
import { tauriCommands } from "@/services/tauriCommands";

export const DEFAULT_VISIBLE_COLUMNS: TableColumnId[] = [
  "artwork",
  "title",
  "artist",
  "album",
  "genre",
  "bpm",
  "key",
  "duration",
  "format",
  "bitrate",
  "year",
  "status",
];

export const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  language: "es",
  keyDisplayNotation: "camelot",
  keyStorageNotation: "traditional",
  id3VersionPolicy: "preserve",
  backupPolicy: "batchOnly",
  defaultArtworkSize: 1000,
  visibleColumns: DEFAULT_VISIBLE_COLUMNS,
  recursiveImport: true,
  lastUsedFolder: null,
  playerVolume: 0.85,
  playerMuted: false,
  waveformColorMode: "3band",
};

export interface SettingsState {
  settings: AppSettings;
  loaded: boolean;
  capabilities: FormatCapabilityMatrix | null;
}

export interface SettingsActions {
  hydrate: () => Promise<void>;
  updateSettings: (partial: Partial<AppSettings>) => Promise<void>;
  toggleColumn: (column: TableColumnId) => Promise<void>;
}

export type SettingsStore = SettingsState & SettingsActions;

function applyThemeClass(theme: "dark" | "light") {
  const root = document.documentElement;
  if (theme === "dark") {
    root.classList.add("dark");
  } else {
    root.classList.remove("dark");
  }
}

export const useSettingsStore = create<SettingsStore>()(
  subscribeWithSelector((set, get) => ({
    settings: DEFAULT_SETTINGS,
    loaded: false,
    capabilities: null,

    hydrate: async () => {
      try {
        const [remoteSettings, capabilities] = await Promise.all([
          tauriCommands.getSettings(),
          tauriCommands.getCapabilitiesMatrix(),
        ]);
        applyThemeClass(remoteSettings.theme);
        set({
          settings: remoteSettings,
          capabilities,
          loaded: true,
        });
      } catch {
        applyThemeClass(get().settings.theme);
        set({ loaded: true });
      }
    },

    updateSettings: async (partial) => {
      const next: AppSettings = { ...get().settings, ...partial };
      applyThemeClass(next.theme);
      set({ settings: next });
      try {
        const persisted = await tauriCommands.updateSettings(next);
        applyThemeClass(persisted.theme);
        set({ settings: persisted });
      } catch {
        // Keep optimistic state if invoked during unit tests without Tauri runtime
      }
    },

    toggleColumn: async (column) => {
      const current = get().settings.visibleColumns;
      const exists = current.includes(column);
      if (exists && current.length <= 2) return;
      const updated = exists
        ? current.filter((c) => c !== column)
        : [...current, column];
      await get().updateSettings({ visibleColumns: updated });
    },
  })),
);
