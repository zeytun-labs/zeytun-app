import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  classifyStartError,
  coverHint,
  coverModeOf,
  formatRunning,
  nextPort,
  resumeAfterRestart,
  shouldTurnOn,
} from "./power";
import { detectPlatform } from "./platform";

describe("coverModeOf", () => {
  it("shows TUN when a profile has both TUN and the system proxy on", () => {
    expect(coverModeOf({ mode: "tun", system_proxy: true })).toBe("tun");
  });
  it("tells system proxy and proxy only apart", () => {
    expect(coverModeOf({ mode: "mixed", system_proxy: true })).toBe("system-proxy");
    expect(coverModeOf({ mode: "mixed", system_proxy: false })).toBe("proxy-only");
    expect(coverModeOf(null)).toBe("proxy-only");
  });
});

describe("classifyStartError", () => {
  it("finds a taken proxy port on every system", () => {
    expect(
      classifyStartError("listen tcp 127.0.0.1:6060: bind: address already in use", 6060),
    ).toEqual({ kind: "port", port: 6060 });
    expect(
      classifyStartError(
        "listen tcp 127.0.0.1:6060: bind: Only one usage of each socket address is normally permitted.",
        6060,
      ),
    ).toEqual({ kind: "port", port: 6060 });
  });
  it("does not offer a new proxy port when another port is taken", () => {
    expect(
      classifyStartError("listen tcp 127.0.0.1:9090: bind: address already in use", 6060).kind,
    ).toBe("other");
  });
  it("recognises a refused password or administrator prompt", () => {
    expect(classifyStartError("Administrator approval was cancelled.", 6060).kind).toBe("permission");
    expect(classifyStartError("operation not permitted", 6060).kind).toBe("permission");
  });
  it("keeps the text of anything else", () => {
    expect(classifyStartError("compile failed: x", 6060)).toEqual({
      kind: "other",
      detail: "compile failed: x",
    });
  });
});

describe("small helpers", () => {
  it("formats running time", () => {
    expect(formatRunning(20_000)).toBe("less than a minute");
    expect(formatRunning(5 * 60_000)).toBe("5 min");
    expect(formatRunning(134 * 60_000)).toBe("2 h 14 min");
    expect(formatRunning(120 * 60_000)).toBe("2 h");
    expect(formatRunning(1500 * 60_000)).toBe("1 d 1 h");
  });
  it("stays inside the port range", () => {
    expect(nextPort(6060)).toBe(6061);
    expect(nextPort(65535)).toBe(1024);
  });
  it("detects the system and words TUN for it", () => {
    expect(detectPlatform("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe("macos");
    expect(detectPlatform("Mozilla/5.0 (Windows NT 10.0; Win64)")).toBe("windows");
    expect(detectPlatform("Mozilla/5.0 (X11; Linux x86_64)")).toBe("linux");
    expect(coverHint("tun", "windows")).toContain("administrator");
  });
});

describe("shouldTurnOn", () => {
  beforeEach(() => {
    const saved = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => saved.get(key) ?? null,
      setItem: (key: string, value: string) => void saved.set(key, value),
      removeItem: (key: string) => void saved.delete(key),
    });
    return () => vi.unstubAllGlobals();
  });

  it("follows the setting", () => {
    expect(shouldTurnOn({ openAs: "last", wasOn: true })).toBe(true);
    expect(shouldTurnOn({ openAs: "last", wasOn: false })).toBe(false);
    expect(shouldTurnOn({ openAs: "on", wasOn: false })).toBe(true);
    expect(shouldTurnOn({ openAs: "off", wasOn: true })).toBe(false);
  });

  it("turns on again after Zeytun restarted itself, but only once", () => {
    resumeAfterRestart();
    expect(shouldTurnOn({ openAs: "off", wasOn: true })).toBe(true);
    expect(shouldTurnOn({ openAs: "off", wasOn: true })).toBe(false);
  });

  it("forgets a restart that did not happen", () => {
    resumeAfterRestart();
    resumeAfterRestart(false);
    expect(shouldTurnOn({ openAs: "off", wasOn: true })).toBe(false);
  });
});
