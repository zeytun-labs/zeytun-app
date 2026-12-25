import type { LocalProxyConfig } from "$lib/core/types";
import type { Platform } from "$lib/platform";

/** Which apps Zeytun covers. Picked before turning it on. */
export type CoverMode = "system-proxy" | "tun" | "proxy-only";

/** What to do when Zeytun opens. */
export type OpenAs = "last" | "on" | "off";

const RESUME_KEY = "zeytun-turn-on-again";

/** Zeytun is about to restart itself: turn on again whatever the setting says. */
export function resumeAfterRestart(resume = true) {
  if (resume) localStorage.setItem(RESUME_KEY, "1");
  else localStorage.removeItem(RESUME_KEY);
}

/** Whether to turn on now that Zeytun opened. Counts a restart only once. */
export function shouldTurnOn({ openAs, wasOn }: { openAs: OpenAs; wasOn: boolean }): boolean {
  const resume = localStorage.getItem(RESUME_KEY) !== null;
  resumeAfterRestart(false);
  if (resume) return true;
  return openAs === "last" ? wasOn : openAs === "on";
}

export type PowerError =
  | { kind: "port"; port: number }
  | { kind: "permission" }
  | { kind: "other"; detail: string };

/** TUN already covers everything, so it wins when both are saved as on. */
export function coverModeOf(
  local: Pick<LocalProxyConfig, "mode" | "system_proxy"> | null | undefined,
): CoverMode {
  if (local?.mode === "tun") return "tun";
  return local?.system_proxy ? "system-proxy" : "proxy-only";
}

/** Turn the core's raw start error into something Home can offer a way out of. */
export function classifyStartError(
  message: string,
  mixedPort: number,
): PowerError {
  // Go says the first on macOS/Linux; Windows words it its own way.
  if (/address already in use|only one usage of each socket address/i.test(message)) {
    const named = message.match(/:(\d{2,5})(?=: )/);
    const port = named ? Number(named[1]) : mixedPort;
    // Another port (the controller's) can't be fixed by moving the proxy port.
    if (port === mixedPort) return { kind: "port", port };
  } else if (
    /administrator|elevat|privilege|cancelled|canceled|not authorized|operation not permitted|access is denied/i.test(
      message,
    )
  ) {
    return { kind: "permission" };
  }
  return { kind: "other", detail: message };
}

/** What to use when TUN's permission is not wanted. System Proxy does nothing on Linux yet. */
export function insteadOfTun(platform: Platform): { mode: CoverMode; title: string } {
  return platform === "linux"
    ? { mode: "proxy-only", title: "Proxy only" }
    : { mode: "system-proxy", title: "System Proxy" };
}

export function nextPort(port: number): number {
  return port >= 65535 ? 1024 : port + 1;
}

export function coverHint(mode: CoverMode, platform: Platform): string {
  if (mode === "system-proxy") {
    return platform === "linux"
      ? "Not available on this desktop"
      : "Browsers and most apps";
  }
  if (mode === "tun") {
    return platform === "windows"
      ? "All apps. Needs administrator access"
      : "All apps. Asks for your password once";
  }
  return "Only apps you set up yourself";
}

/** "2 h 14 min", for the line under the power button. */
export function formatRunning(ms: number): string {
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 1) return "less than a minute";
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const rest = minutes % 60;
  if (days > 0) return hours > 0 ? `${days} d ${hours} h` : `${days} d`;
  if (hours > 0) return rest > 0 ? `${hours} h ${rest} min` : `${hours} h`;
  return `${rest} min`;
}
