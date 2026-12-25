import { describe, expect, test } from "vitest";
import {
  appMatch,
  appNameOf,
  countWhere,
  DAY,
  HOUR,
  nextRuleId,
  readAdvanced,
  readHost,
  readWebsites,
  ruleLook,
  ruleMatches,
  timeLeft,
  whichRule,
} from "./rules";
import type { Rule, RuleType, TempRule } from "./types";

const rule = (id: number, kind: RuleType, value: string, outbound = "direct", more = {}): Rule => ({
  id, kind, value, outbound, comment: "", enabled: true, ...more,
});
const temp = (id: number, kind: RuleType, value: string, more = {}): TempRule => ({
  ...rule(id, kind, value), expires_at: 1_000, ...more,
});

describe("reading what people type", () => {
  test.each([
    ["https://www.Example.com/path?q=1", "www.example.com"],
    ["*.example.com", "example.com"],
    [".ir", "ir"],
    ["example.com:8443", "example.com"],
    ["münchen.de", "xn--mnchen-3ya.de"],
    ["10.0.0.1", "10.0.0.1"],
    ["2001:db8::1", "2001:db8::1"],
    ["https://[2001:db8::1]:443/", "2001:db8::1"],
    ["two words", null],
    ["exa$mple.com", null],
    ["1.2", null],
    ["", null],
  ])("host of %s", (text, host) => expect(readHost(text)).toBe(host));

  test("websites become one rule", () => {
    expect(readWebsites("a.com, https://b.com/x a.com", true)).toEqual({
      match: { kind: "DOMAIN-SUFFIX", value: "a.com,b.com" },
    });
    expect(readWebsites("a.com", false)).toEqual({ match: { kind: "DOMAIN", value: "a.com" } });
    expect(readWebsites("10.0.0.1", true)).toEqual({ match: { kind: "IP-CIDR", value: "10.0.0.1" } });
    expect(readWebsites("10.0.0.1 a.com", true)).toHaveProperty("problem");
    expect(readWebsites(" ", true)).toHaveProperty("problem");
  });

  test.each<[RuleType, string, string | null]>([
    ["IP-CIDR", "10.0.0.0/8, 2001:db8::/32", "10.0.0.0/8,2001:db8::/32"],
    ["IP-CIDR", "10.0.0.0/33", null],
    ["IP-CIDR", "10.0.0.256", null],
    ["DEST-PORT", "443, 8000-9000", "443,8000:9000"],
    ["DEST-PORT", "9000-8000", null],
    ["DEST-PORT", "70000", null],
    ["DOMAIN-REGEX", "^ads[0-9]+\\.", "^ads[0-9]+\\."],
    ["DOMAIN-REGEX", "(ads", null],
    ["DOMAIN-REGEX", "a(?=b)", null],
    ["DOMAIN-REGEX", "(?i)ads", "(?i)ads"],
    ["DOMAIN-KEYWORD", "Google", "google"],
    ["PROTOCOL", "", null],
  ])("%s %s", (kind, text, value) => {
    const result = readAdvanced(kind, text);
    if (value === null) expect(result).toHaveProperty("problem");
    else expect(result).toEqual({ match: { kind, value } });
  });
});

describe("apps", () => {
  test("a Mac app covers its whole folder", () => {
    const match = appMatch({ name: "Chrome", path: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" });
    expect(match).toEqual({ kind: "PROCESS-PATH-REGEX", value: "^/Applications/Google Chrome\\.app/" });
    expect(appNameOf(match.kind, match.value)).toBe("Google Chrome");
    for (const path of ["/Applications/Google Chrome.app/Contents/Helper", "/Applications/Google Chrome.app"]) {
      expect(ruleMatches(match, { app: { name: "x", path } })).toBe(true);
    }
  });
  test("elsewhere it is the file", () => {
    const match = appMatch({ name: "firefox.exe", path: "C:\\Program Files\\Mozilla\\firefox.exe" });
    expect(match.kind).toBe("PROCESS-PATH");
    expect(appNameOf(match.kind, match.value)).toBe("firefox");
  });
  test("a comma in the path does not split it", () => {
    for (const path of ["/Applications/Me, Inc.app/x", "/opt/a,b/run"]) {
      const match = appMatch({ name: "x", path });
      expect(match.value).not.toContain(",");
      expect(ruleMatches(match, { app: { name: "x", path } })).toBe(true);
    }
  });
  test("without a path only the name is known", () => {
    expect(appMatch({ name: "curl", path: "" })).toEqual({ kind: "PROCESS-NAME", value: "curl" });
  });
});

test("rules are named in plain words", () => {
  expect(ruleLook(rule(1, "DOMAIN-SUFFIX", "ir"))).toEqual({ name: ".ir", type: "every address with this ending" });
  expect(ruleLook(rule(1, "DOMAIN", "a.com,b.com,c.com")).name).toBe("a.com +2 more");
  expect(ruleLook(rule(1, "IP-CIDR", "10.0.0.0/8")).type).toBe("IP range");
  expect(ruleLook(rule(1, "PROTOCOL", "bittorrent")).name).toBe("Torrents");
});

test("time left", () => {
  const at = (ms: number) => timeLeft({ expires_at: ms }, 0);
  expect(at(42 * 60_000)).toEqual({ text: "42 min left", soon: true });
  expect(at(HOUR)).toEqual({ text: "1 h left", soon: false });
  expect(at(DAY).text).toBe("1 day left");
  expect(at(5 * DAY).text).toBe("5 days left");
  expect(timeLeft({ expires_at: 0, session: true }, 0).text).toBe("Until restart");
});

describe("which rule decides", () => {
  const rules = [
    rule(5, "PROCESS-NAME", "curl", "root-policy"),
    rule(6, "DOMAIN-SUFFIX", "example.com", "block", { enabled: false }),
    rule(7, "DOMAIN-SUFFIX", "example.com"),
    rule(8, "IP-CIDR", "10.0.0.0/8, 2001:db8::/32"),
    rule(9, "FINAL", "", "root-policy"),
  ];
  const ask = (host: string, list: TempRule[] = []) => whichRule({ host }, { rules, temp: list }, 500);

  test("skips rules that are off and counts what it can't know", () => {
    expect(ask("www.example.com")).toMatchObject({ rule: { id: 7 }, position: 3, maybe: 1 });
    expect(ask("notexample.com")).toMatchObject({ rule: { kind: "FINAL" }, position: null });
  });
  test("temporary rules come first until they end", () => {
    expect(ask("example.com", [temp(1, "DOMAIN", "example.com")])).toMatchObject({ temporary: true });
    expect(ask("example.com", [temp(1, "DOMAIN", "example.com", { expires_at: 400 })])).toMatchObject({ temporary: false });
    expect(ask("example.com", [temp(1, "DOMAIN", "example.com", { expires_at: 0, session: true })])).toMatchObject({ temporary: true });
  });
  test("IP ranges", () => {
    expect(ask("10.20.30.40")).toMatchObject({ rule: { id: 8 } });
    expect(ask("2001:db8:1::5")).toMatchObject({ rule: { id: 8 } });
    expect(ask("11.0.0.1")).toMatchObject({ rule: { id: 9 } });
  });
  test("apps", () => {
    expect(whichRule({ app: { name: "curl", path: "/usr/bin/curl" } }, { rules, temp: [] }, 0)).toMatchObject({ rule: { id: 5 } });
  });
});

test("new ids ignore session rules and the last rule", () => {
  expect(nextRuleId([rule(4, "DOMAIN", "a.com"), rule(7_999_999_999_999_999, "DOMAIN", "b.com"), rule(1e6, "FINAL", "")])).toBe(5);
  expect(nextRuleId([])).toBe(1);
});

test("counts leave out the last rule", () => {
  expect(countWhere([rule(1, "DOMAIN", "a", "p"), rule(2, "DOMAIN", "a", "block"), rule(3, "FINAL", "")])).toEqual({ server: 1, direct: 0, block: 1 });
});
