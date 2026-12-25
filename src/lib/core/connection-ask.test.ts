import { describe, expect, it } from "vitest";
import type { PendingAsk } from "./api";
import {
  answeredText,
  askingApps,
  countryOf,
  lastPlace,
  mainPlace,
  notNow,
  secondsLeft,
  sitesText,
  timeoutText,
} from "./connection-ask";
import type { Rule } from "./types";

const ask = (id: string, over: Partial<PendingAsk> = {}): PendingAsk => ({
  id,
  process_name: "Telegram.app",
  process_path: "/Applications/Telegram.app/Contents/MacOS/Telegram",
  process_bundle: "/Applications/Telegram.app",
  dest_host: "a.org",
  dest_port: "443",
  dest_ip: null,
  group_key: null,
  timeout_ms: 60_000,
  expires_at_ms: 0,
  ...over,
});
const curl = { process_name: "curl", process_path: "/usr/bin/curl", process_bundle: null };

describe("askingApps", () => {
  it("puts all that one app waits for together, oldest app first", () => {
    const helper = "/Applications/Telegram.app/Contents/Helpers/net";
    const apps = askingApps([
      ask("1"),
      ask("2", curl),
      ask("3", { dest_host: "b.org", process_path: helper }),
      ask("4", { dest_port: "80" }),
    ]);
    expect(apps.map((app) => [app.title, app.sites, app.asks.length])).toEqual([
      ["Telegram", ["a.org", "b.org"], 3],
      ["curl", ["a.org"], 1],
    ]);
    expect(apps[1].key).toBe("/usr/bin/curl");
  });

  it("falls back to the name of an app without a path", () => {
    expect(askingApps([ask("1", { process_bundle: null, process_path: "" })])[0].key).toBe("Telegram.app");
  });
});

describe("places", () => {
  const final = (outbound: string) => [{ kind: "FINAL", outbound } as Rule];

  it("offers where things go anyway, unless that is not a server", () => {
    expect(lastPlace(final("p-1"))).toBe("p-1");
    expect(lastPlace([])).toBe("root-policy");
    expect(mainPlace("p-1")).toBe("p-1");
    expect(mainPlace("direct")).toBe("root-policy");
    expect(mainPlace("block")).toBe("root-policy");
  });

  it("says what happens without an answer", () => {
    expect(timeoutText("p-1", "Streaming", 42)).toBe("Uses Streaming in 42 s");
    expect(timeoutText("block", "Blocked", 3)).toBe("Blocked in 3 s");
    expect(secondsLeft(10_500, 10_000)).toBe(1);
    expect(secondsLeft(1, 10_000)).toBe(0);
  });

  it("closing keeps every waiting app on that until the restart", () => {
    expect(notNow(askingApps([ask("1"), ask("2", curl)]), "direct")).toEqual({
      apps: ["/Applications/Telegram.app", "/usr/bin/curl"],
      site: null,
      to: "direct",
      keep: "restart",
    });
  });
});

describe("answeredText", () => {
  const one = [{ name: "Telegram.app" }];
  const three = [...one, { name: "Figma" }, { name: "steam.exe" }];
  it.each([
    [one, null, "p-1", "Telegram uses Streaming"],
    [one, null, "block", "Telegram is blocked"],
    [three, null, "p-1", "3 apps use Streaming"],
    [three, null, "block", "3 apps are blocked"],
    [three, null, "direct", "3 apps go direct"],
    [three, "a.org", "direct", "a.org goes direct"],
  ])("%#", (apps, site, to, text) => {
    expect(answeredText({ apps, site, to }, "Streaming")).toBe(text);
  });
});

it("sitesText counts what does not fit", () => {
  expect(sitesText(["a.org"])).toBe("a.org");
  expect(sitesText(["a.org", "b.org", "c.org"])).toBe("a.org and 2 more");
});

it("countryOf turns a code into a flag and a name", () => {
  expect(countryOf("NL")).toEqual({ flag: "🇳🇱", name: "Netherlands" });
  expect(countryOf(null)).toBeNull();
  expect(countryOf("??")).toBeNull();
});
