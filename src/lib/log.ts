import { invoke } from "@tauri-apps/api/core";

type Level = "error" | "warn" | "info";

/** At most this many forwarded lines per second, so a render loop that logs
 * on every frame can't flood the IPC channel or the log file. */
const MAX_PER_SECOND = 20;

let installed = false;
let windowStart = 0;
let sentInWindow = 0;

function describe(value: unknown): string {
  if (value instanceof Error) return value.stack || `${value.name}: ${value.message}`;
  if (typeof value === "string") return value;
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

/** Send one line to the persistent app log (`logs/zeytun.log`). Never throws. */
export function logToFile(level: Level, ...parts: unknown[]) {
  const now = Date.now();
  if (now - windowStart > 1000) {
    windowStart = now;
    sentInWindow = 0;
  }
  if (++sentInWindow > MAX_PER_SECOND) return;
  // Drop console styling: "%c" markers in the format string and the CSS
  // arguments that go with them (Svelte's dev warnings use these).
  if (typeof parts[0] === "string" && parts[0].includes("%c")) {
    const styles = parts[0].split("%c").length - 1;
    parts = [parts[0].replaceAll("%c", ""), ...parts.slice(1 + styles)];
  }
  const message = parts.map(describe).join(" ");
  invoke("log_frontend", { level, message }).catch(() => {
    /* logging must never break the caller */
  });
}

/**
 * Mirror console.error / console.warn and uncaught errors into the persistent
 * log, so issues users hit (e.g. a popup that fails to show) leave evidence.
 * Safe to call more than once per window.
 */
export function installErrorLogging() {
  if (installed || typeof window === "undefined") return;
  installed = true;

  for (const level of ["error", "warn"] as const) {
    const original = console[level].bind(console);
    console[level] = (...args: unknown[]) => {
      original(...args);
      logToFile(level, ...args);
    };
  }

  window.addEventListener("error", (event) => {
    logToFile("error", "uncaught:", event.error ?? event.message);
  });
  window.addEventListener("unhandledrejection", (event) => {
    logToFile("error", "unhandled rejection:", event.reason);
  });
}
