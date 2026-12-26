import { previewDurableUiSetting, readDurableUiSetting } from '../utils/durableUiSettings';
import { create } from "zustand";

const UI_CONFIG_STORAGE_KEY = "agtools.ui_config.v1";

export type TimeDisplayMode = "switch" | "refresh";

export interface UiConfigState {
  /** Time shown on the card: 'switch' (default) or 'refresh' */
  timeDisplayMode: TimeDisplayMode;
  setTimeDisplayMode: (value: TimeDisplayMode) => void;
  /**
   * Cards that differ from the general mode.
   * Not saved; returning to the general mode removes the entry.
   */
  cardTimeModes: Map<string, TimeDisplayMode>;
  setCardTimeMode: (id: string, mode: TimeDisplayMode) => void;
}

interface PersistedUiConfig {
  timeDisplayMode?: TimeDisplayMode;
  // ponytail: the old showSwitchTime/showRefreshTime pair is now one mode
  showSwitchTime?: boolean;
  showRefreshTime?: boolean;
}

function loadUiConfig(): { timeDisplayMode: TimeDisplayMode } {
  try {
    const raw = readDurableUiSetting(UI_CONFIG_STORAGE_KEY);
    if (!raw) return { timeDisplayMode: "switch" };
    const parsed = JSON.parse(raw) as PersistedUiConfig;
    if (parsed.timeDisplayMode === "refresh") {
      return { timeDisplayMode: "refresh" };
    }
    if (parsed.timeDisplayMode === "switch") {
      return { timeDisplayMode: "switch" };
    }
    // The default time shown is the switch time (last_used)
    return { timeDisplayMode: "switch" };
  } catch {
    return { timeDisplayMode: "switch" };
  }
}

function persistUiConfig(state: { timeDisplayMode: TimeDisplayMode }) {
  previewDurableUiSetting(UI_CONFIG_STORAGE_KEY, JSON.stringify({ timeDisplayMode: state.timeDisplayMode }));
}

const initial = loadUiConfig();

export const useUiConfigStore = create<UiConfigState>((set, get) => ({
  ...initial,
  setTimeDisplayMode: (value) => {
    set({ timeDisplayMode: value });
    persistUiConfig(get());
  },
  cardTimeModes: new Map<string, TimeDisplayMode>(),
  setCardTimeMode: (id, mode) => {
    const globalMode = get().timeDisplayMode;
    set((s) => {
      const next = new Map(s.cardTimeModes);
      if (mode === globalMode) {
        next.delete(id); // same as the general mode: no override needed
      } else {
        next.set(id, mode);
      }
      return { cardTimeModes: next };
    });
  },
}));

export function reloadUiTimeDisplayPreference(): void {
  useUiConfigStore.setState(loadUiConfig());
}
