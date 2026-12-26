import { enable, isEnabled, disable } from '@tauri-apps/plugin-autostart';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { coreSetHideOnClose, nightReportSet } from '$lib/core/api';
import type { OpenAs } from '$lib/power';
import { isPetChoice, type PetChoice } from '$lib/components/pet/sprites';

export const SETTINGS_STORAGE_KEY = "zeytun-settings";

/**
 * Bump when stored settings need a one-time migration; see `migrateSettings`.
 * 2: pre-release updates default to on while Zeytun ships only beta builds.
 */
export const SETTINGS_VERSION = 2;

export interface Settings {
  launchAtLogin: boolean;
  openAs: OpenAs;
  /** Whether Zeytun was on the last time someone chose. */
  wasOn: boolean;
  autoUpdateGeoIp: boolean;
  receivePrereleaseUpdates: boolean;
  internetTestUrl: string;
  proxyTestUrl: string;
  networkConfigUrl: string;
  stunServer: string;
  logLevel: string;
  hideOnClose: boolean;
  soundsEnabled: boolean;
  nightReport: boolean;
  /** Hours without using the computer that count as away. */
  nightAwayHours: number;
  nightSkipQuiet: boolean;
  wrappedMonthly: boolean;
  wrappedYearly: boolean;
  hideSitesWhenSharing: boolean;
  /** Who sits on the box under the power button. */
  pet: PetChoice;
  settingsVersion: number;
}

export const defaultSettings: Settings = {
  launchAtLogin: false,
  openAs: "last",
  // Before there was a choice, Zeytun always turned on when it opened.
  wasOn: true,
  autoUpdateGeoIp: true,
  // Every Zeytun release is currently a beta; with this off, the updater would
  // offer nothing at all.
  receivePrereleaseUpdates: true,
  internetTestUrl: "http://google.com/",
  proxyTestUrl: "http://cp.cloudflare.com/",
  networkConfigUrl: "https://mensura.cdn-apple.com/api/v1/gm/config",
  stunServer: "stun.voipgate.com:3478",
  logLevel: "info",
  hideOnClose: true,
  soundsEnabled: true,
  nightReport: true,
  nightAwayHours: 3,
  nightSkipQuiet: true,
  wrappedMonthly: true,
  wrappedYearly: true,
  hideSitesWhenSharing: true,
  pet: "fox",
  settingsVersion: SETTINGS_VERSION,
};

/**
 * Merge stored settings over the defaults and apply one-time migrations.
 * Settings are saved as a whole object, so a stored `false` may just be an
 * old default rather than a user choice.
 */
export function migrateSettings(stored: Partial<Settings>): Settings {
  const settings: Settings = { ...defaultSettings, ...stored };
  const version = stored.settingsVersion ?? 1;
  if (version < 2) {
    // v1 stored the old `false` default for everyone who saved any setting.
    settings.receivePrereleaseUpdates = true;
  }
  // The old way of writing the default address.
  if (settings.internetTestUrl === "google.com") {
    settings.internetTestUrl = defaultSettings.internetTestUrl;
  }
  if (!isPetChoice(settings.pet)) settings.pet = defaultSettings.pet;
  settings.settingsVersion = SETTINGS_VERSION;
  return settings;
}

class SettingsStore {
  settings = $state<Settings>({ ...defaultSettings });
  ready = $state(false);
  #loading: Promise<void> | null = null;

  /**
   * Idempotent and awaitable: concurrent callers share one load, so startup can
   * `await` settings before reading a toggle (e.g. autoUpdateGeoIp) without
   * re-running the autostart/hide-on-close sync.
   */
  init(): Promise<void> {
    if (typeof window === "undefined" || this.ready) return Promise.resolve();
    return (this.#loading ??= this.#load());
  }

  async #load() {
    try {
      const stored = localStorage.getItem(SETTINGS_STORAGE_KEY);
      if (stored) {
        const parsed = JSON.parse(stored);
        this.settings = migrateSettings(parsed);
        if ((parsed.settingsVersion ?? 1) < SETTINGS_VERSION) this.save();
      }

      // OS-level sync belongs to the main window; popups (connection-ask)
      // only need the stored values and lack the autostart permission.
      if (getCurrentWindow().label !== "main") {
        this.ready = true;
        return;
      }

      // Sync real OS autostart state with the UI state.
      const autostartEnabled = await isEnabled();
      this.settings.launchAtLogin = autostartEnabled;

      // Sync hide on close to rust backend
      await coreSetHideOnClose(this.settings.hideOnClose);
      await this.syncNightReport();
    } catch (e) {
      console.error("Failed to load settings:", e);
    }

    this.ready = true;
  }

  /** The backend watches for nights, so it needs to know what was chosen. */
  syncNightReport() {
    const { nightReport, nightAwayHours, nightSkipQuiet } = this.settings;
    return nightReportSet(nightReport, nightAwayHours, nightSkipQuiet);
  }

  save() {
    localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(this.settings));
  }
}

export const settingsStore = new SettingsStore();
