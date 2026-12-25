import type { AskAnswer, AskKeep, PendingAsk } from "./api";
import { DEFAULT_POLICY_TAG } from "./constants";
import type { Rule } from "./types";
import { appTitle } from "./connections";
import { whereOf } from "./rules";

/** Everything one app is waiting for. */
export type AskingApp = {
  key: string;
  /** As the system calls it, for looking up its icon. */
  name: string;
  title: string;
  path: string;
  bundle: string | null;
  sites: string[];
  /** Oldest first; the first one is shown. */
  asks: PendingAsk[];
};

/** Must stay the same as `PendingAsk::app` in Rust. */
const appKey = (ask: PendingAsk) => ask.process_bundle ?? (ask.process_path || ask.process_name);

export function askingApps(asks: readonly PendingAsk[]): AskingApp[] {
  const apps = new Map<string, AskingApp>();
  for (const ask of asks) {
    const key = appKey(ask);
    let app = apps.get(key);
    if (!app) {
      app = {
        key,
        name: ask.process_name,
        title: appTitle(ask.process_name),
        path: ask.process_path,
        bundle: ask.process_bundle,
        sites: [],
        asks: [],
      };
      apps.set(key, app);
    }
    app.asks.push(ask);
    if (!app.sites.includes(ask.dest_host)) app.sites.push(ask.dest_host);
  }
  return [...apps.values()];
}

/** "api.telegram.org", or "api.telegram.org and 2 more". */
export function sitesText(sites: readonly string[]): string {
  const [first = "", ...rest] = sites;
  return rest.length > 0 ? `${first} and ${rest.length} more` : first;
}

/** Where things go when nobody answers. */
export const lastPlace = (rules: readonly Rule[]): string =>
  rules.find((rule) => rule.kind === "FINAL")?.outbound ?? DEFAULT_POLICY_TAG;

/** What the big button offers. Direct and Block have buttons of their own. */
export const mainPlace = (last: string): string =>
  whereOf(last) === "server" ? last : DEFAULT_POLICY_TAG;

/** What happens on its own, `name` being the place it goes. */
export const timeoutText = (last: string, name: string, seconds: number): string =>
  whereOf(last) === "block" ? `Blocked in ${seconds} s` : `Uses ${name} in ${seconds} s`;

export const secondsLeft = (expiresAt: number, now: number): number =>
  Math.max(0, Math.ceil((expiresAt - now) / 1000));

export const KEEPS: { value: AskKeep; label: string }[] = [
  { value: "always", label: "Always" },
  { value: "hour", label: "1 hour" },
  { value: "day", label: "1 day" },
  { value: "restart", label: "Until restart" },
];

export const keepLabel = (keep: AskKeep): string =>
  KEEPS.find((item) => item.value === keep)?.label ?? "";

/** "Telegram uses Main group", "3 apps are blocked", "a.com goes direct". */
export function answeredText(
  answered: { apps: readonly { name: string }[]; site: string | null; to: string },
  placeName: string,
): string {
  const { apps, site, to } = answered;
  const many = !site && apps.length > 1;
  const who = site ?? (many ? `${apps.length} apps` : appTitle(apps[0]?.name ?? ""));
  const where = whereOf(to);
  if (where === "block") return `${who} ${many ? "are" : "is"} blocked`;
  if (where === "direct") return `${who} ${many ? "go" : "goes"} direct`;
  return `${who} ${many ? "use" : "uses"} ${placeName}`;
}

/** Leaving without an answer: what would happen anyway, without asking again. */
export const notNow = (apps: readonly AskingApp[], last: string): AskAnswer => ({
  apps: apps.map((app) => app.key),
  site: null,
  to: last,
  keep: "restart",
});

const names =
  typeof Intl.DisplayNames === "function" ? new Intl.DisplayNames(["en"], { type: "region" }) : null;

/** Flag and name of an ISO country code. */
export function countryOf(iso: string | null): { flag: string; name: string } | null {
  if (!iso || !/^[A-Z]{2}$/i.test(iso)) return null;
  const code = iso.toUpperCase();
  const flag = String.fromCodePoint(...[...code].map((c) => c.charCodeAt(0) + 127397));
  const name = names?.of(code);
  return name && name !== code ? { flag, name } : null;
}
