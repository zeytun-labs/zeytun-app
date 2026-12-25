import type {
  AppUsage,
  ConnDto,
  InspectorSnapshot,
  Rule,
  RuleSet,
  TempRule,
  TrafficTopEntry,
} from "$lib/core/types";
import type { ProcessStat } from "$lib/stores/dashboardStore.svelte";
import { parseAddress, splitValues, type RuleMatch } from "./rules";
import { countOf } from "./server-view";

// ---- Keeping the list up to date ----

/** Mirrors `INSPECTOR_RECENT_CAP` in src-tauri/src/lib.rs. */
export const RECENT_CAP = 1000;

/** Closed connections held by the page, newest first, plus the position of
 * the last push they reflect (see `InspectorSnapshot`). */
export type RecentState = { rows: ConnDto[]; end: number; generation: number };

export const emptyRecent: RecentState = { rows: [], end: 0, generation: 0 };

/**
 * Apply one pushed payload to the rows the page already holds. Returns the
 * new state, or `null` when the page can't safely continue from this payload
 * and must pull a full snapshot instead.
 */
export function mergeRecent(prev: RecentState, ev: InspectorSnapshot): RecentState | null {
  if (ev.full) {
    return { rows: ev.recent, end: ev.recentEnd, generation: ev.generation };
  }
  // `ev.recent` holds the newest rows (newest first) covering positions
  // (ev.recentEnd - ev.recent.length, ev.recentEnd].
  if (ev.generation !== prev.generation) return null; // cleared since
  if (ev.recentEnd <= prev.end) return prev; // nothing newer than what we hold
  const missing = ev.recentEnd - prev.end;
  if (missing > ev.recent.length) return null; // gap: rows in between were never seen
  const rows = [...ev.recent.slice(0, missing), ...prev.rows].slice(0, RECENT_CAP);
  return { rows, end: ev.recentEnd, generation: ev.generation };
}

export type ConnKind = "open" | "closed" | "blocked";

/** Only blocked connections are marked as errors. */
export const kindOf = (conn: Pick<ConnDto, "status">): ConnKind =>
  conn.status === "error" ? "blocked" : conn.status === "active" ? "open" : "closed";

export function splitKinds(active: ConnDto[], recent: ConnDto[]): Record<ConnKind, ConnDto[]> {
  const kinds: Record<ConnKind, ConnDto[]> = { open: [], closed: [], blocked: [] };
  for (const conn of active) kinds[kindOf(conn)].push(conn);
  for (const conn of recent) kinds[kindOf(conn)].push(conn);
  return kinds;
}

// ---- Words for one connection ----

/** "1.2.3.4:443" or "[2001:db8::1]:443" as its two parts. */
export function splitPort(address: string): { host: string; port: string | null } {
  const bracket = address.match(/^\[(.+)\](?::(\d+))?$/);
  if (bracket) return { host: bracket[1], port: bracket[2] ?? null };
  const plain = address.match(/^([^:]*):(\d+)$/);
  return plain ? { host: plain[1], port: plain[2] } : { host: address, port: null };
}

/** The website, or the bare address when there is no name. */
export const siteOf = (conn: Pick<ConnDto, "host" | "address">): string =>
  splitPort(conn.host || conn.address).host;

/** App names as people know them: no ".exe". */
export const appTitle = (name: string): string => name.replace(/\.(app|exe)$/i, "") || "Unknown app";

/** What a rule for this website should match. */
export function siteMatch(site: string): RuleMatch {
  const address = parseAddress(site);
  return address
    ? { kind: "IP-CIDR", value: `${site}/${address.bits}` }
    : { kind: "DOMAIN-SUFFIX", value: site.toLowerCase() };
}

/** "Now", "2 min", "3 h", "2 d". */
export function ageText(sinceSecs: number, now: number): string {
  const minutes = Math.floor((now / 1000 - sinceSecs) / 60);
  if (minutes < 1) return "Now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
}

/** "6 seconds", "4 minutes", "2 hours 5 minutes". */
export function lastedText(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  if (total < 1) return "Less than a second";
  if (total < 60) return countOf(total, "second");
  const minutes = Math.floor(total / 60);
  if (minutes < 60) return countOf(minutes, "minute");
  const rest = minutes % 60;
  const hours = countOf(Math.floor(minutes / 60), "hour");
  return rest ? `${hours} ${countOf(rest, "minute")}` : hours;
}

// ---- Which rule sent it there ----

const list = (name: string, values: string[], cut = "") =>
  values.length === 1
    ? `${name}=${values[0]}`
    : cut && values.length > 3
      ? `${name}=[${values.slice(0, 3).join(" ")}${cut === "none" ? "" : cut}]`
      : `${name}=[${values.join(" ")}]`;

function portsText(prefix: string, values: string[]): string {
  const ports = values.filter((value) => !value.includes(":"));
  const ranges = values.filter((value) => value.includes(":"));
  return [
    ports.length ? list(`${prefix}port`, ports) : "",
    ranges.length ? list(`${prefix}port_range`, ranges) : "",
  ]
    .filter(Boolean)
    .join(" ");
}

/** The rule the way zeytun-core writes it down (the items' `String()` in route/rule). */
export function coreText(rule: RuleMatch): string {
  const values = splitValues(rule.value);
  switch (rule.kind) {
    case "DOMAIN":
      return list("domain", values, "...");
    case "DOMAIN-SUFFIX":
      return list("domain_suffix", values, "...");
    case "DOMAIN-KEYWORD":
      return list("domain_keyword", values, "...");
    case "DOMAIN-REGEX":
      return list("domain_regex", values, "none");
    case "IP-CIDR":
      return list("ip_cidr", values.map(withPrefix), "...");
    case "PROCESS-NAME":
      return list("process_name", values);
    case "PROCESS-PATH":
      return list("process_path", values);
    case "PROCESS-PATH-REGEX":
      return list("process_path_regex", values, "none");
    case "PROTOCOL":
      return list("protocol", values);
    case "DEST-PORT":
      return portsText("", values);
    case "IN-PORT":
      return portsText("source_", values);
    case "GEOIP":
    case "GEOSITE":
      return list(
        "rule_set",
        values.map((value) =>
          /^geo(ip|site)-/.test(value) ? value : `${rule.kind.toLowerCase()}-${value}`,
        ),
      );
    default:
      return "";
  }
}

const withPrefix = (value: string) => {
  const address = value.includes("/") ? null : parseAddress(value);
  return address ? `${value}/${address.bits}` : value;
};

export type Decider =
  | { by: "rule"; rule: Rule; position: number }
  | { by: "temp"; rule: TempRule }
  | { by: "set"; set: RuleSet }
  /** No rule matched. */
  | { by: "last" }
  /** Rules were not in use. */
  | { by: "mode" }
  /** A rule that was changed or deleted since. */
  | { by: "gone" };

/** What the core said about the connection, found back in the lists. */
export function deciderOf(
  conn: Pick<ConnDto, "rule" | "route">,
  lists: { rules: readonly Rule[]; temp: readonly TempRule[]; sets: readonly RuleSet[] },
): Decider {
  // Some versions add what the rule does: "domain=a.com => route(direct)".
  const text = conn.rule.split(" => ")[0].trim();
  if (!text || text === "final") return { by: "last" };
  if (text.includes("clash_mode=")) return { by: "mode" };
  const set = lists.sets.find((item) => text === `rule_set=${item.tag}`);
  if (set) return { by: "set", set };

  const regular = lists.rules.filter((rule) => rule.kind !== "FINAL");
  const same = (rule: Rule) => coreText(rule) === text && rule.outbound === conn.route;
  const temp = lists.temp.find(same);
  if (temp) return { by: "temp", rule: temp };
  const at = regular.findIndex(same);
  return at < 0 ? { by: "gone" } : { by: "rule", rule: regular[at], position: at + 1 };
}

// ---- Apps ----

export type AppRow = {
  /** As the backend knows it; also the row's id. */
  name: string;
  title: string;
  /** Empty when the app has not been online since Zeytun opened. */
  path: string;
  up: number;
  down: number;
  open: string[];
  server: number;
  direct: number;
};

/** Apps online now together with what every app used in the period. */
export function appRows(live: readonly ProcessStat[], usage: readonly AppUsage[]): AppRow[] {
  const rows = new Map<string, AppRow>();
  const rowOf = (name: string) => {
    let row = rows.get(name);
    if (!row) {
      row = { name, title: appTitle(name), path: "", up: 0, down: 0, open: [], server: 0, direct: 0 };
      rows.set(name, row);
    }
    return row;
  };
  for (const app of usage) {
    Object.assign(rowOf(app.name), { server: app.proxy_bytes, direct: app.direct_bytes });
  }
  for (const app of live) {
    Object.assign(rowOf(app.name), {
      path: app.path,
      up: app.uploadSpeed,
      down: app.downloadSpeed,
      open: app.connectionIds,
    });
  }
  return [...rows.values()];
}

/** The same website can be stored once per port. */
export function topSites(entries: readonly TrafficTopEntry[], limit: number) {
  const bytes = new Map<string, number>();
  for (const entry of entries) {
    const site = splitPort(entry.name).host;
    bytes.set(site, (bytes.get(site) ?? 0) + entry.up + entry.down);
  }
  return [...bytes]
    .map(([site, total]) => ({ site, bytes: total }))
    .sort((a, b) => b.bytes - a.bytes)
    .slice(0, limit);
}
