import { describe, expect, test } from "vitest";
import type { ConnDto, InspectorSnapshot, Rule, RuleSet, TempRule } from "$lib/core/types";
import {
  RECENT_CAP,
  ageText,
  appRows,
  coreText,
  deciderOf,
  lastedText,
  mergeRecent,
  siteMatch,
  siteOf,
  splitKinds,
  splitPort,
  topSites,
  type RecentState,
} from "./connections";

const row = (id: string): ConnDto => ({
  id,
  status: "completed",
  policy: "direct",
  route: "direct",
  isProxy: false,
  processName: "",
  processPath: "",
  host: id,
  address: "",
  network: "tcp",
  protocol: "",
  rule: "",
  upBytes: 0,
  downBytes: 0,
  createdAt: 0,
  endedAt: 0,
  durationMs: 0,
});

const delta = (ids: string[], recentEnd: number, generation = 0): InspectorSnapshot => ({
  active: [],
  recent: ids.map(row),
  full: false,
  recentEnd,
  generation,
});

const state = (ids: string[], end: number, generation = 0): RecentState => ({
  rows: ids.map(row),
  end,
  generation,
});

const idsOf = (s: RecentState | null) => s?.rows.map((r) => r.id);

describe("mergeRecent", () => {
  test("full snapshot replaces everything", () => {
    const next = mergeRecent(state(["a"], 1), { ...delta(["z", "y"], 9, 3), full: true });
    expect(idsOf(next)).toEqual(["z", "y"]);
    expect(next).toMatchObject({ end: 9, generation: 3 });
  });

  test("contiguous delta is prepended, newest first", () => {
    const next = mergeRecent(state(["b", "a"], 2), delta(["d", "c"], 4));
    expect(idsOf(next)).toEqual(["d", "c", "b", "a"]);
    expect(next?.end).toBe(4);
  });

  test("delta with nothing new keeps the rows", () => {
    const prev = state(["b", "a"], 2);
    expect(idsOf(mergeRecent(prev, delta([], 2)))).toEqual(["b", "a"]);
  });

  test("overlapping delta only adds rows the page doesn't have", () => {
    // Page already holds up to 3; the push covers (2, 4].
    const next = mergeRecent(state(["c", "b", "a"], 3), delta(["d", "c"], 4));
    expect(idsOf(next)).toEqual(["d", "c", "b", "a"]);
  });

  test("stale delta is ignored", () => {
    const next = mergeRecent(state(["c", "b", "a"], 3), delta(["b"], 2));
    expect(idsOf(next)).toEqual(["c", "b", "a"]);
    expect(next?.end).toBe(3);
  });

  test("gap asks for a resync", () => {
    // Push covers (5, 6] but the page stopped at 2: rows 3..5 are missing.
    expect(mergeRecent(state(["b", "a"], 2), delta(["f"], 6))).toBeNull();
  });

  test("other generation asks for a resync", () => {
    expect(mergeRecent(state(["a"], 1, 0), delta(["b"], 2, 1))).toBeNull();
  });

  test("result is capped like the backend buffer", () => {
    const prev = state(
      Array.from({ length: RECENT_CAP }, (_, i) => `old${i}`),
      RECENT_CAP,
    );
    const next = mergeRecent(prev, delta(["new"], RECENT_CAP + 1));
    expect(next?.rows).toHaveLength(RECENT_CAP);
    expect(next?.rows[0].id).toBe("new");
  });
});

describe("words", () => {
  test("splits the port off every kind of address", () => {
    expect(splitPort("1.2.3.4:443")).toEqual({ host: "1.2.3.4", port: "443" });
    expect(splitPort("[2001:db8::1]:53")).toEqual({ host: "2001:db8::1", port: "53" });
    expect(splitPort("2001:db8::1")).toEqual({ host: "2001:db8::1", port: null });
    expect(splitPort("example.com")).toEqual({ host: "example.com", port: null });
    expect(siteOf({ host: "", address: "1.2.3.4:80" })).toBe("1.2.3.4");
  });

  test("a rule for a website covers its subdomains, an address only itself", () => {
    expect(siteMatch("I.ytimg.com")).toEqual({ kind: "DOMAIN-SUFFIX", value: "i.ytimg.com" });
    expect(siteMatch("1.2.3.4")).toEqual({ kind: "IP-CIDR", value: "1.2.3.4/32" });
    expect(siteMatch("2001:db8::1")).toEqual({ kind: "IP-CIDR", value: "2001:db8::1/128" });
  });

  test("times", () => {
    expect(ageText(100, 159_000)).toBe("Now");
    expect(ageText(100, 160_000)).toBe("1 min");
    expect(ageText(0, 3 * 3600_000)).toBe("3 h");
    expect(ageText(0, 49 * 3600_000)).toBe("2 d");
    // The clock was moved back.
    expect(ageText(100, 0)).toBe("Now");
    expect(lastedText(0)).toBe("Less than a second");
    expect(lastedText(1)).toBe("1 second");
    expect(lastedText(125)).toBe("2 minutes");
    expect(lastedText(3600)).toBe("1 hour");
    expect(lastedText(7500)).toBe("2 hours 5 minutes");
  });

  test("blocked connections are kept apart, open or not", () => {
    const at = (id: string, status: ConnDto["status"]) => ({ ...row(id), status });
    const kinds = splitKinds([at("a", "active"), at("b", "error")], [at("c", "completed"), at("d", "error")]);
    expect(kinds.open.map((r) => r.id)).toEqual(["a"]);
    expect(kinds.closed.map((r) => r.id)).toEqual(["c"]);
    expect(kinds.blocked.map((r) => r.id)).toEqual(["b", "d"]);
  });
});

describe("deciderOf", () => {
  const rule = (id: number, kind: Rule["kind"], value: string, outbound = "main"): Rule => ({
    id,
    kind,
    value,
    outbound,
    comment: "",
  });
  const set = { id: "s", tag: "ruleset-1" } as RuleSet;
  const lists = {
    rules: [
      rule(1, "DOMAIN-SUFFIX", "ytimg.com", "direct"),
      rule(2, "DOMAIN-SUFFIX", "ytimg.com"),
      rule(3, "IP-CIDR", "1.2.3.4, 10.0.0.0/8"),
      rule(0, "FINAL", ""),
    ],
    temp: [{ ...rule(9, "DOMAIN", "a.com"), expires_at: 0 } as TempRule],
    sets: [set],
  };
  const ask = (text: string, route = "main") => deciderOf({ rule: text, route }, lists);

  test("finds the rule and its place, also between two that match the same", () => {
    expect(ask("domain_suffix=ytimg.com")).toMatchObject({ by: "rule", position: 2 });
    expect(ask("domain_suffix=ytimg.com => route(main)")).toMatchObject({ position: 2 });
    expect(ask("ip_cidr=[1.2.3.4/32 10.0.0.0/8]")).toMatchObject({ position: 3 });
  });

  test("everything that is not in the list", () => {
    expect(ask("domain=a.com")).toMatchObject({ by: "temp" });
    expect(ask("rule_set=ruleset-1")).toEqual({ by: "set", set });
    expect(ask("")).toEqual({ by: "last" });
    expect(ask("clash_mode=Global")).toEqual({ by: "mode" });
    expect(ask("domain_suffix=deleted.com")).toEqual({ by: "gone" });
  });

  test("writes rules like the core", () => {
    const text = (kind: Rule["kind"], value: string) => coreText({ kind, value });
    expect(text("DOMAIN", "a,b,c,d")).toBe("domain=[a b c...]");
    expect(text("DOMAIN-REGEX", "a,b,c,d")).toBe("domain_regex=[a b c]");
    expect(text("PROCESS-PATH", "/a,/b,/c,/d")).toBe("process_path=[/a /b /c /d]");
    expect(text("DEST-PORT", "25,8000:9000")).toBe("port=25 port_range=8000:9000");
    expect(text("IN-PORT", "80,81")).toBe("source_port=[80 81]");
    expect(text("GEOSITE", "ir")).toBe("rule_set=geosite-ir");
  });
});

describe("apps", () => {
  test("joins what is online with what was used", () => {
    const live = [{ name: "chrome.exe", path: "C:\\chrome.exe", uploadSpeed: 1, downloadSpeed: 2, connectionIds: ["x"] }];
    const rows = appRows(live as never, [
      { name: "Steam", proxy_bytes: 5, direct_bytes: 6 },
      { name: "chrome.exe", proxy_bytes: 7, direct_bytes: 0 },
    ]);
    expect(rows).toHaveLength(2);
    expect(rows[0]).toMatchObject({ name: "Steam", path: "", open: [], server: 5, direct: 6 });
    expect(rows[1]).toMatchObject({ title: "chrome", down: 2, open: ["x"], server: 7 });
  });

  test("adds up one website's ports", () => {
    const at = (name: string, down: number) => ({ name, up: 1, down });
    expect(topSites([at("1.1.1.1:443", 5), at("a.com", 7), at("1.1.1.1:53", 5)], 1)).toEqual([
      { site: "1.1.1.1", bytes: 12 },
    ]);
  });
});
