import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { stripTerminalControls } from "$lib/core/log-message";
import type { LogLine } from "$lib/core/logs";
import { settingsStore } from "./settings.svelte";

interface LogEvent {
  level: number;
  message: string;
}

const MAX_LOGS = 2000;
/** The core can write hundreds of lines a second; the page changes this often. */
const FLUSH_MS = 250;

// Lower is more serious. Lines above the chosen level are not kept.
const LOG_LEVELS: Record<string, number> = {
  panic: 0,
  fatal: 1,
  error: 2,
  warn: 3,
  warning: 3,
  info: 4,
  debug: 5,
  trace: 6,
};

class LogsStore {
  /** Oldest first. Replaced as a whole, never changed in place. */
  logs = $state.raw<LogLine[]>([]);
  #waiting: LogLine[] = [];
  #timer: ReturnType<typeof setTimeout> | null = null;
  #unlisten: UnlistenFn | null = null;
  #nextId = 0;

  async init() {
    if (this.#unlisten) return;
    this.#unlisten = await listen<LogEvent>("core-log-event", ({ payload }) => {
      if (payload.level > (LOG_LEVELS[settingsStore.settings.logLevel] ?? 4)) return;
      this.#waiting.push({
        id: this.#nextId++,
        at: Date.now(),
        level: payload.level,
        message: stripTerminalControls(payload.message),
      });
      this.#timer ??= setTimeout(() => this.#flush(), FLUSH_MS);
    });
  }

  #flush() {
    this.#timer = null;
    const lines = this.#waiting;
    this.#waiting = [];
    if (lines.length > 0) this.logs = [...this.logs, ...lines].slice(-MAX_LOGS);
  }

  clear() {
    this.#waiting = [];
    this.logs = [];
  }

  stopListening() {
    if (this.#timer !== null) clearTimeout(this.#timer);
    this.#timer = null;
    this.#unlisten?.();
    this.#unlisten = null;
  }
}

export const logsStore = new LogsStore();
