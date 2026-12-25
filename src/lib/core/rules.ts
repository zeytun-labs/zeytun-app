import type { ProcessStat } from "$lib/stores/dashboardStore.svelte";
import type { Rule, RuleSet, RuleType, TempRule } from "./types";

/** Where a rule sends something. Each has its own color in the app. */
export type Where = "server" | "direct" | "block";

export const whereOf = (outbound: string): Where =>
  outbound === "direct" ? "direct" : outbound === "block" ? "block" : "server";

export type RuleWhat = "app" | "website" | "advanced";
export type RuleMatch = { kind: RuleType; value: string };

const APP_KINDS: readonly RuleType[] = ["PROCESS-NAME", "PROCESS-PATH", "PROCESS-PATH-REGEX"];
export const isAppKind = (kind: RuleType) => APP_KINDS.includes(kind);

export type AdvancedKind = { kind: RuleType; label: string; hint: string; placeholder: string };

export const ADVANCED_KINDS: readonly AdvancedKind[] = [
  { kind: "IP-CIDR", label: "IP address or range", hint: "Separate several with a comma", placeholder: "10.0.0.0/8" },
  { kind: "DEST-PORT", label: "Port", hint: "One port, or a range like 8000-9000", placeholder: "443" },
  { kind: "DOMAIN-KEYWORD", label: "Word in the address", hint: "Every website with this word in its address", placeholder: "google" },
  { kind: "DOMAIN-REGEX", label: "Address pattern", hint: "A regular expression for website addresses", placeholder: "^ads[0-9]+\\." },
  { kind: "PROTOCOL", label: "Kind of connection", hint: "For example every torrent", placeholder: "bittorrent" },
  { kind: "PROCESS-NAME", label: "App file name", hint: "The exact name of the app's file", placeholder: "firefox.exe" },
  { kind: "PROCESS-PATH", label: "App file location", hint: "The full path of the app's file", placeholder: "/usr/bin/curl" },
  { kind: "PROCESS-PATH-REGEX", label: "App location pattern", hint: "A regular expression for the full path", placeholder: "^/opt/games/" },
  { kind: "IN-PORT", label: "Port on this computer", hint: "The port the app sends from", placeholder: "5000" },
];

/** Kinds this app no longer offers, but old profiles may still have. */
const OLD_KINDS: readonly AdvancedKind[] = [
  { kind: "GEOIP", label: "Country list", hint: "Needs a rule set with this name", placeholder: "ir" },
  { kind: "GEOSITE", label: "Website list", hint: "Needs a rule set with this name", placeholder: "ads" },
];

export const PROTOCOLS: readonly { value: string; label: string }[] = [
  { value: "bittorrent", label: "Torrents" },
  { value: "quic", label: "QUIC" },
  { value: "http", label: "HTTP (not encrypted)" },
  { value: "tls", label: "HTTPS and other TLS" },
  { value: "stun", label: "Calls (STUN)" },
  { value: "dtls", label: "Calls (DTLS)" },
  { value: "ssh", label: "SSH" },
  { value: "rdp", label: "Remote Desktop" },
  { value: "ntp", label: "Clock (NTP)" },
  { value: "dns", label: "DNS" },
];

export const advancedKind = (kind: RuleType): AdvancedKind | undefined =>
  [...ADVANCED_KINDS, ...OLD_KINDS].find((item) => item.kind === kind);

/** The core splits every value the same way, patterns included. */
export const splitValues = (value: string): string[] =>
  value
    .split(/[,\n]/)
    .map((part) => part.trim())
    .filter(Boolean);

/** "Google Chrome" out of a path, a file name, or a pattern made by `appMatch`. */
export function appNameOf(kind: RuleType, value: string): string {
  let text = splitValues(value)[0] ?? value;
  if (kind === "PROCESS-PATH-REGEX") {
    text = text.replace(/^\^/, "").replace(/\$$/, "").replace(/\\([^A-Za-z0-9])/g, "$1");
  }
  const parts = text.split(/[/\\]/).filter(Boolean);
  const name = parts.find((part) => /\.app$/i.test(part)) ?? parts.at(-1) ?? text;
  return name.replace(/\.(app|exe)$/i, "") || value;
}

const SHORT_KINDS: Partial<Record<RuleType, string>> = {
  DOMAIN: "only this address",
  "DOMAIN-SUFFIX": "and subdomains",
  "DOMAIN-KEYWORD": "word in the address",
  "DOMAIN-REGEX": "address pattern",
  "DEST-PORT": "port",
  "IN-PORT": "port on this computer",
  GEOIP: "country list",
  GEOSITE: "website list",
  PROTOCOL: "kind of connection",
};

/** Name and kind of a rule, the way people would say it. */
export function ruleLook(rule: RuleMatch): { name: string; type: string } {
  const values = splitValues(rule.value);
  const first = values[0] ?? "";
  const more = values.length > 1 ? ` +${values.length - 1} more` : "";
  if (rule.kind === "FINAL") return { name: "Everything else", type: "no rule above matched" };
  if (isAppKind(rule.kind)) return { name: appNameOf(rule.kind, rule.value) + more, type: "App" };
  if (rule.kind === "DOMAIN-SUFFIX" && first && !first.replace(/^\./, "").includes(".")) {
    return { name: `.${first.replace(/^\./, "")}${more}`, type: "every address with this ending" };
  }
  if (rule.kind === "IP-CIDR") {
    return { name: first + more, type: /\//.test(first) ? "IP range" : "IP address" };
  }
  if (rule.kind === "PROTOCOL") {
    const known = PROTOCOLS.find((item) => item.value === first);
    return { name: (known?.label ?? first) + more, type: SHORT_KINDS.PROTOCOL! };
  }
  return { name: first + more || "(empty)", type: SHORT_KINDS[rule.kind] ?? rule.kind };
}

export function whatOf(kind: RuleType): RuleWhat {
  if (isAppKind(kind)) return "app";
  return kind === "DOMAIN" || kind === "DOMAIN-SUFFIX" ? "website" : "advanced";
}

/**
 * The rule for an app. On a Mac it covers everything inside the app's folder,
 * helpers included; elsewhere it is the app's own file.
 */
export function appMatch(app: Pick<ProcessStat, "name" | "path">): RuleMatch {
  if (!app.path) return { kind: "PROCESS-NAME", value: app.name };
  const bundle = app.path.match(/^(.*?\.app)(?:[/\\]|$)/)?.[1];
  if (bundle) return { kind: "PROCESS-PATH-REGEX", value: `^${escapePattern(bundle)}/` };
  // A comma would be read as two values, so such a path has to be a pattern.
  if (/[,\n]/.test(app.path)) {
    return { kind: "PROCESS-PATH-REGEX", value: `^${escapePattern(app.path)}$` };
  }
  return { kind: "PROCESS-PATH", value: app.path };
}

const escapePattern = (text: string) =>
  text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/[,\n]/g, ".");

// ---- Reading what people type ----

function parseIPv4(text: string): bigint | null {
  const parts = text.split(".");
  if (parts.length !== 4) return null;
  let result = 0n;
  for (const part of parts) {
    if (!/^(0|[1-9]\d{0,2})$/.test(part) || Number(part) > 255) return null;
    result = (result << 8n) | BigInt(part);
  }
  return result;
}

function parseIPv6(text: string): bigint | null {
  if (!text.includes(":") || !/^[0-9a-f:.]+$/i.test(text)) return null;
  let source = text;
  const tail = source.slice(source.lastIndexOf(":") + 1);
  if (tail.includes(".")) {
    const four = parseIPv4(tail);
    if (four === null) return null;
    source = `${source.slice(0, -tail.length)}${(four >> 16n).toString(16)}:${(four & 0xffffn).toString(16)}`;
  }
  const halves = source.split("::");
  if (halves.length > 2) return null;
  const groups = (half: string) => (half ? half.split(":") : []);
  const head = groups(halves[0]);
  const rest = halves.length === 2 ? groups(halves[1]) : [];
  const missing = 8 - head.length - rest.length;
  if (halves.length === 2 ? missing < 1 : missing !== 0) return null;
  const all = [...head, ...Array<string>(halves.length === 2 ? missing : 0).fill("0"), ...rest];
  let result = 0n;
  for (const group of all) {
    if (!/^[0-9a-f]{1,4}$/i.test(group)) return null;
    result = (result << 16n) | BigInt(`0x${group}`);
  }
  return result;
}

type Address = { bits: 32 | 128; value: bigint };

export function parseAddress(text: string): Address | null {
  const four = parseIPv4(text);
  if (four !== null) return { bits: 32, value: four };
  const six = parseIPv6(text);
  return six === null ? null : { bits: 128, value: six };
}

function parseRange(text: string): (Address & { prefix: number }) | null {
  const [ip, length, extra] = text.split("/");
  const address = parseAddress(ip);
  if (!address || extra !== undefined) return null;
  if (length === undefined) return { ...address, prefix: address.bits };
  if (!/^\d{1,3}$/.test(length) || Number(length) > address.bits) return null;
  return { ...address, prefix: Number(length) };
}

function inRange(address: Address, range: string): boolean {
  const parsed = parseRange(range);
  if (!parsed || parsed.bits !== address.bits) return false;
  const shift = BigInt(parsed.bits - parsed.prefix);
  return parsed.value >> shift === address.value >> shift;
}

/** A pasted link, "*.example.com" or "Example.com" as a plain host name. */
export function readHost(text: string): string | null {
  const trimmed = text.trim().replace(/^\*?\./, "");
  if (!trimmed || /\s/.test(trimmed)) return null;
  if (parseAddress(trimmed)) return trimmed.toLowerCase();
  const link = /^[a-z][a-z0-9+.-]*:\/\//i.test(trimmed) ? trimmed : `http://${trimmed}`;
  let host: string;
  try {
    // An unknown scheme keeps its host unparsed, so read all of them as http.
    host = new URL(link.replace(/^[^:]+:/, "http:")).hostname;
  } catch {
    return null;
  }
  host = host.replace(/^\[|\]$/g, "").replace(/\.$/, "").replace(/^\*\./, "");
  if (parseAddress(host)) return trimmed.includes(host) ? host : null;
  const label = /^[a-z0-9_](?:[a-z0-9_-]{0,61}[a-z0-9_])?$/;
  return host.length <= 253 && host.split(".").every((part) => label.test(part)) ? host : null;
}

export type ReadResult = { match: RuleMatch } | { problem: string };

/** One or more websites as one rule. */
export function readWebsites(text: string, subdomains: boolean): ReadResult {
  const parts = text.split(/[\s,]+/).filter(Boolean);
  if (parts.length === 0) return { problem: "Type a website" };
  const hosts: string[] = [];
  for (const part of parts) {
    const host = readHost(part);
    if (!host) return { problem: `“${part}” is not a website address` };
    if (!hosts.includes(host)) hosts.push(host);
  }
  const addresses = hosts.filter((host) => parseAddress(host)).length;
  if (addresses > 0 && addresses < hosts.length) {
    return { problem: "Put IP addresses in a rule of their own" };
  }
  const value = hosts.join(",");
  if (addresses > 0) return { match: { kind: "IP-CIDR", value } };
  return { match: { kind: subdomains ? "DOMAIN-SUFFIX" : "DOMAIN", value } };
}

/** Go's patterns are close to, but not the same as, the ones here. */
function toPattern(source: string): RegExp | null {
  const flags = source.match(/^\(\?([ims]+)\)/);
  try {
    return new RegExp(flags ? source.slice(flags[0].length) : source, flags?.[1] ?? "");
  } catch {
    return null;
  }
}

function patternProblem(source: string): string | null {
  // Fine here, but refused by the core.
  if (/\(\?<?[=!]/.test(source) || /\\[1-9]/.test(source)) {
    return "Patterns with look-ahead or back references are not supported";
  }
  // The other way around: fine in the core, but unknown here.
  if (/\(\?P<|\[\[:|\\[AzQEC]/.test(source)) return null;
  return toPattern(source) ? null : `“${source}” is not a complete pattern`;
}

function readPort(text: string): string | null {
  const parts = text.split(/\s*[-:]\s*/);
  if (parts.length > 2) return null;
  const valid = (part: string) => /^\d{1,5}$/.test(part) && Number(part) >= 1 && Number(part) <= 65535;
  if (parts.length === 1) return valid(parts[0]) ? String(Number(parts[0])) : null;
  if (!parts.every(valid) || Number(parts[0]) > Number(parts[1])) return null;
  return parts.map(Number).join(":");
}

/** Checked here because the core refuses all rules when one value is wrong. */
export function readAdvanced(kind: RuleType, text: string): ReadResult {
  const parts = splitValues(text);
  if (parts.length === 0) return { problem: "Fill in what it is for" };
  const values: string[] = [];
  for (const part of parts) {
    switch (kind) {
      case "IP-CIDR":
        if (!parseRange(part)) return { problem: `“${part}” is not an IP address or range` };
        values.push(part);
        break;
      case "DEST-PORT":
      case "IN-PORT": {
        const port = readPort(part);
        if (!port) return { problem: `“${part}” is not a port between 1 and 65535` };
        values.push(port);
        break;
      }
      case "DOMAIN-REGEX":
      case "PROCESS-PATH-REGEX": {
        const problem = patternProblem(part);
        if (problem) return { problem };
        values.push(part);
        break;
      }
      case "DOMAIN-KEYWORD":
        values.push(part.toLowerCase());
        break;
      default:
        values.push(part);
    }
  }
  return { match: { kind, value: values.join(",") } };
}

// ---- Temporary rules ----

const MINUTE = 60_000;
export const HOUR = 60 * MINUTE;
export const DAY = 24 * HOUR;

export type TimeLeft = { text: string; soon: boolean };

export function timeLeft(rule: Pick<TempRule, "expires_at" | "session">, now: number): TimeLeft {
  if (rule.session || !rule.expires_at) return { text: "Until restart", soon: false };
  const left = rule.expires_at - now;
  if (left <= 0) return { text: "Time is up", soon: true };
  const minutes = Math.ceil(left / MINUTE);
  if (minutes < 60) return { text: `${minutes} min left`, soon: true };
  const hours = Math.round(left / HOUR);
  if (hours < 24) return { text: `${hours} h left`, soon: false };
  const days = Math.round(left / DAY);
  return { text: `${days} ${days === 1 ? "day" : "days"} left`, soon: false };
}

/** "Ends at 15:14", "Ends tomorrow at 09:00" or "Ends on 28 Dec at 09:00". */
export function endsText(expiresAt: number, now: number): string {
  const end = new Date(expiresAt);
  const time = end.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const startOfDay = (at: Date) => new Date(at.getFullYear(), at.getMonth(), at.getDate()).getTime();
  const days = Math.round((startOfDay(end) - startOfDay(new Date(now))) / DAY);
  if (days <= 0) return `Ends at ${time}`;
  if (days === 1) return `Ends tomorrow at ${time}`;
  return `Ends on ${end.toLocaleDateString([], { day: "numeric", month: "short" })} at ${time}`;
}

// ---- Which rule decides ----

export type Question = { host: string } | { app: Pick<ProcessStat, "name" | "path"> };

const fileName = (path: string) => path.split(/[/\\]/).pop() ?? path;

/** Whether a rule matches; null when it depends on something not asked. */
export function ruleMatches(rule: RuleMatch, question: Question): boolean | null {
  const values = splitValues(rule.value);
  if ("app" in question) {
    const { name, path } = question.app;
    if (!isAppKind(rule.kind)) return null;
    if (rule.kind === "PROCESS-NAME") {
      return values.some((value) => value === name || (!!path && value === fileName(path)));
    }
    if (rule.kind === "PROCESS-PATH") return values.includes(path);
    // A running Mac app may be listed by its folder; rules are about what is inside.
    const inside = /\.app$/.test(path) ? `${path}/` : path;
    return values.some((value) => toPattern(value)?.test(inside) ?? false);
  }
  const { host } = question;
  const address = parseAddress(host);
  switch (rule.kind) {
    case "DOMAIN":
      return values.some((value) => value.toLowerCase() === host);
    case "DOMAIN-SUFFIX":
      return values.some((value) => {
        const suffix = value.toLowerCase();
        return suffix.startsWith(".")
          ? host.endsWith(suffix)
          : host === suffix || host.endsWith(`.${suffix}`);
      });
    case "DOMAIN-KEYWORD":
      return !address && values.some((value) => host.includes(value.toLowerCase()));
    case "DOMAIN-REGEX":
      return !address && values.some((value) => toPattern(value)?.test(host) ?? false);
    case "IP-CIDR":
      return !!address && values.some((value) => inRange(address, value));
    default:
      return null;
  }
}

export type Decision = {
  rule: Rule | TempRule;
  /** Position in "Always on", from 1; null for temporary rules and the last one. */
  position: number | null;
  temporary: boolean;
  /** Rules above it that could still win, for example for one app or port. */
  maybe: number;
};

/** Reads the lists in the core's own order: temporary, always on, everything else. */
export function whichRule(
  question: Question,
  lists: { rules: readonly Rule[]; temp: readonly TempRule[] },
  now: number,
): Decision | null {
  let maybe = 0;
  const check = (rule: Rule) => {
    if (rule.enabled === false) return false;
    const result = ruleMatches(rule, question);
    if (result === null) maybe++;
    return result === true;
  };
  for (const rule of lists.temp) {
    if (!rule.session && rule.expires_at <= now) continue;
    if (check(rule)) return { rule, position: null, temporary: true, maybe };
  }
  const regular = lists.rules.filter((rule) => rule.kind !== "FINAL");
  for (const [i, rule] of regular.entries()) {
    if (check(rule)) return { rule, position: i + 1, temporary: false, maybe };
  }
  const last = lists.rules.find((rule) => rule.kind === "FINAL");
  return last ? { rule: last, position: null, temporary: false, maybe } : null;
}

// ---- Lists ----

/** Session rules count down from here, so new ids must stay below it. */
const SESSION_IDS = 7_000_000_000_000_000;

export function nextRuleId(rules: readonly Pick<Rule, "id" | "kind">[]): number {
  const ids = rules.filter((rule) => rule.kind !== "FINAL" && rule.id < SESSION_IDS).map((rule) => rule.id);
  return Math.max(0, ...ids) + 1;
}

export function countWhere(rules: readonly Rule[]): Record<Where, number> {
  const count = { server: 0, direct: 0, block: 0 };
  for (const rule of rules) if (rule.kind !== "FINAL") count[whereOf(rule.outbound)]++;
  return count;
}

export const setName = (set: Pick<RuleSet, "name" | "tag" | "source">): string =>
  set.name?.trim() || set.source.split(/[/\\]/).pop()?.replace(/\.srs$/i, "") || set.tag;

export function setSource(set: Pick<RuleSet, "type" | "source">): string {
  if (set.type !== "remote") return "From a file";
  try {
    return `From ${new URL(set.source).hostname}`;
  } catch {
    return "From a link";
  }
}
