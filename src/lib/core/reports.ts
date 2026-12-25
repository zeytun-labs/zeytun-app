import { parseAddress } from "./rules";
import { appTitle } from "./connections";
import type { CoreProfile, NightApp, NightDetail, NightRow, UsageDetail, UsageSpan } from "./types";
import {
  changeText,
  dayBars,
  monthLabel,
  monthName,
  monthOf,
  monthSpan,
  totalOf,
  wayName,
  wayRows,
  type Month,
} from "./usage-month";
import { formatBytes } from "$lib/utils";
import { splitFlag } from "./server-view";

const size = (bytes: number) => formatBytes(bytes).toString();
const at = (secs: number) => new Date(secs * 1000);
export const clockText = (secs: number) =>
  at(secs).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

// ---- Nights ----

/** Same as in the backend. */
const QUIET_BYTES = 20 * 1024 * 1024;
export const isQuiet = (row: Pick<NightRow, "bytes" | "new_apps">) =>
  row.bytes < QUIET_BYTES && row.new_apps.length === 0;

/** "Last night", "Wednesday night", then the date. */
export function nightTitle(row: Pick<NightRow, "started_at" | "ended_at">, now: Date): string {
  if (at(row.ended_at).toDateString() === now.toDateString()) return "Last night";
  // Someone who left at 01:12 on Thursday went to bed on Wednesday night.
  const evening = at(row.started_at - 12 * 3600);
  if (now.getTime() - evening.getTime() < 6.5 * 24 * 3600_000) {
    return `${evening.toLocaleDateString("en-US", { weekday: "long" })} night`;
  }
  return evening.toLocaleDateString("en-US", { month: "long", day: "numeric" });
}

export function nightHint(row: NightRow): string {
  if (isQuiet(row)) return "A quiet night";
  const apps = `${row.apps} ${row.apps === 1 ? "app" : "apps"} online`;
  return row.new_apps.length > 0 ? `${apps}, ${row.new_apps.length} new` : apps;
}

/** How long something was really online; the computer may have slept. */
export function onlineText(
  night: Pick<NightDetail, "started_at" | "ended_at" | "slots" | "slot_secs">,
): string {
  // The first and last slots are only partly inside the night.
  const seconds = Math.min(night.slots.length * night.slot_secs, night.ended_at - night.started_at);
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} minutes`;
  const hours = Math.round(minutes / 60);
  return hours === 1 ? "1 hour" : `${hours} hours`;
}

const slotCount = (night: Pick<NightDetail, "started_at" | "ended_at" | "slot_secs">) =>
  Math.max(1, Math.ceil((night.ended_at - Math.floor(night.started_at / 60) * 60) / night.slot_secs));

/** The night in at most `most` even steps, and the length of one in seconds. */
export function nightLine(night: NightDetail, most = 48): { values: number[]; step: number } {
  const count = slotCount(night);
  const join = Math.ceil(count / most);
  const values = new Array<number>(Math.ceil(count / join)).fill(0);
  for (const slot of night.slots) {
    values[Math.min(values.length - 1, Math.floor(slot.index / join))] += slot.proxy_bytes + slot.direct_bytes;
  }
  return { values, step: join * night.slot_secs };
}

/** "all night", "around 03:20", "until 01:40", "from 05:10" or both ends. */
export function whenText(app: Pick<NightApp, "first" | "last" | "peak">, night: NightDetail): string {
  const count = slotCount(night);
  const time = (slot: number) => clockText(night.started_at + slot * night.slot_secs);
  const long = app.last - app.first + 1;
  if (long >= count * 0.7) return "all night";
  if (long * night.slot_secs <= 1800) return `around ${time(app.peak)}`;
  const early = app.first <= 2;
  const late = app.last >= count - 3;
  if (early) return `until ${time(app.last + 1)}`;
  if (late) return `from ${time(app.first)}`;
  return `${time(app.first)} to ${time(app.last + 1)}`;
}

export type Finding = {
  app: string;
  title: string;
  text: string;
  /** What the button does: any rule, or one that skips the server. */
  action: "rule" | "direct";
};

const MUCH_SERVER_DATA = 100 * 1024 * 1024;

/** At most three things from a night that deserve a look. */
export function findings(night: NightDetail, profile: CoreProfile | null): Finding[] {
  const found: Finding[] = [];
  for (const name of night.new_apps) {
    const app = night.list.find((item) => item.name === name);
    if (!app) continue;
    const through = splitFlag(wayName(profile, app.tag).name).name;
    found.push({
      app: name,
      title: `${appTitle(name)} went online for the first time`,
      text:
        app.sites > 1
          ? `${app.sites} sites, ${through === "Direct" ? "direct" : `through ${through}`}`
          : app.top_site || "One site",
      action: "rule",
    });
  }
  const heavy = night.list
    .filter((app) => app.proxy_bytes >= MUCH_SERVER_DATA && !night.new_apps.includes(app.name) && app.name)
    .sort((a, b) => b.proxy_bytes - a.proxy_bytes)[0];
  const rest = found.slice(0, heavy ? 2 : 3);
  if (heavy) {
    rest.push({
      app: heavy.name,
      title: `${appTitle(heavy.name)} used ${size(heavy.proxy_bytes)} of your server data`,
      text: "If it works without the server, send it direct.",
      action: "direct",
    });
  }
  return rest;
}

// ---- Wrapped ----

export type Period = { kind: "month"; month: Month } | { kind: "year"; year: number };

export const periodKey = (period: Period) =>
  period.kind === "year" ? `${period.year}` : `${period.month.year}-${period.month.month}`;

export const periodName = (period: Period, now: Date) =>
  period.kind === "year" ? `${period.year}` : monthLabel(period.month, now);

export function periodSpan(period: Period): UsageSpan {
  if (period.kind === "month") return monthSpan(period.month);
  const start = (year: number) => Math.floor(new Date(year, 0, 1).getTime() / 1000);
  return { since: start(period.year), until: start(period.year + 1) };
}

const before = (period: Period): Period =>
  period.kind === "year"
    ? { kind: "year", year: period.year - 1 }
    : { kind: "month", month: monthOf(new Date(period.month.year, period.month.month - 1, 1)) };
export const periodBefore = before;

/** The first day someone can look at it. A year doesn't wait for January. */
export const readyOn = (period: Period): Date =>
  period.kind === "year"
    ? new Date(period.year, 11, 31)
    : new Date(period.month.year, period.month.month + 1, 1);

/** Finished months and years with something stored, and the running year. */
export function wrappedPeriods(firstTs: number | null, now: Date): Period[] {
  if (firstTs === null) return [];
  const first = at(firstTs);
  const years: Period[] = [];
  for (let year = now.getFullYear(); year >= first.getFullYear() && years.length < 20; year--) {
    years.push({ kind: "year", year });
  }
  const months: Period[] = [];
  let month = monthOf(new Date(now.getFullYear(), now.getMonth() - 1, 1));
  while (new Date(month.year, month.month + 1, 1) > first && months.length < 12) {
    months.push({ kind: "month", month });
    month = monthOf(new Date(month.year, month.month - 1, 1));
  }
  return [...months, ...years];
}

export type CardVisual =
  | { kind: "logo" }
  | { kind: "icon"; app: string }
  | { kind: "bars"; values: number[]; best: number; from: string; to: string }
  | { kind: "clock"; hours: number[]; best: number }
  | { kind: "donut"; parts: { bytes: number; direct: boolean }[] }
  | { kind: "facts"; rows: { label: string; value: string }[] }
  | { kind: "line"; values: number[]; from: string; to: string };

export type CardRow = { label: string; value: string; app?: string; dot?: { direct: boolean; step: number } };

/** Everything a card says; how it looks is up to the drawing. */
export type Card = {
  id: "cover" | "total" | "app" | "hour" | "site" | "ways" | "summary" | "night";
  tone: "plain" | "green" | "orange";
  /** Shown at the top right. */
  period: string;
  kicker?: string;
  title: string;
  note?: string;
  caption?: string;
  visual?: CardVisual;
  rows?: CardRow[];
};

/** What an image may show. */
export type Names = { apps: boolean; sites: boolean };
export const ALL_NAMES: Names = { apps: true, sites: true };

const COUNTS = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight"];

function shareText(part: number, whole: number): string {
  const share = part / whole;
  if (share >= 0.95) return "nearly everything you used";
  if (share >= 0.6) return "most of everything you used";
  if (share >= 0.45) return "half of everything you used";
  if (share >= 0.29) return "a third of everything you used";
  if (share >= 0.22) return "a quarter of everything you used";
  return `${Math.max(1, Math.round(share * 100))}% of everything you used`;
}

function hourPerson(hour: number): string {
  if (hour >= 21 || hour < 5) return "Night owl";
  if (hour < 11) return "Early bird";
  return hour < 17 ? "Day person" : "Evening person";
}

const isName = (site: string) => site !== "" && !parseAddress(site);

export function wrappedCards(
  detail: UsageDetail,
  period: Period,
  options: { profile: CoreProfile | null; now: Date; comparable: boolean; names?: Names },
): Card[] {
  const { profile, now, names = ALL_NAMES } = options;
  const label = periodName(period, now);
  const isYear = period.kind === "year";
  const { since } = periodSpan(period);

  const parts = new Array<number>(isYear ? 12 : 0).fill(0);
  const hours = new Array<number>(24).fill(0);
  let server = 0;
  let direct = 0;
  for (const hour of detail.hours) {
    const when = at(since + hour.index * 3600);
    const bytes = hour.proxy_bytes + hour.direct_bytes;
    server += hour.proxy_bytes;
    direct += hour.direct_bytes;
    hours[when.getHours()] += bytes;
    if (isYear) parts[when.getMonth()] += bytes;
  }
  if (!isYear) parts.push(...dayBars(detail.hours, period.month, now).map((bar) => bar.server + bar.direct));
  const total = server + direct;
  if (total === 0) return [];

  const best = parts.indexOf(Math.max(...parts));
  const bestHour = hours.indexOf(Math.max(...hours));
  const partName = (i: number) =>
    isYear
      ? monthName({ year: period.year, month: i })
      : `${monthName(period.month)} ${i + 1}`;
  // Someone who started in October didn't use "2 GB every day" of the year.
  const first = Math.max(since, detail.first_ts ?? since);
  const end = Math.min(periodSpan(period).until, now.getTime() / 1000);
  const days = Math.max(1, Math.round((end - first) / 86400));
  const clock = `${String(bestHour).padStart(2, "0")}:00`;
  const percent = `${Math.round((server / total) * 100)}%`;
  const app = detail.apps.find((item) => item.name);

  const cards: Card[] = [];
  cards.push({
    id: "total",
    tone: "plain",
    period: label,
    kicker: "You used",
    title: size(total),
    note: `That is ${size(total / days)} every day.`,
    visual: { kind: "bars", values: parts, best, from: partName(0), to: partName(parts.length - 1) },
    caption:
      !isYear && options.comparable && detail.before > 0
        ? change(total, detail.before, periodName(before(period), now))
        : `${partName(best)} was your biggest ${isYear ? "month" : "day"}.`,
  });
  if (app) {
    cards.push({
      id: "app",
      tone: "plain",
      period: label,
      kicker: "Your number one app",
      title: names.apps ? appTitle(app.name) : "A secret",
      note: `${size(totalOf(app))}, ${shareText(totalOf(app), total)}.`,
      visual: names.apps ? { kind: "icon", app: app.name } : { kind: "logo" },
      rows: names.apps
        ? detail.apps
            .filter((item) => item.name && item !== app)
            .slice(0, 3)
            .map((item) => ({ label: appTitle(item.name), value: size(totalOf(item)), app: item.name }))
        : undefined,
    });
  }
  cards.push({
    id: "hour",
    tone: "plain",
    period: label,
    kicker: "You are a",
    title: hourPerson(bestHour),
    visual: { kind: "clock", hours, best: bestHour },
    caption: "The hour you used the most data.",
  });
  const sites = detail.sites.filter((site) => isName(site.name));
  if (sites.length > 0) {
    const online = sites[0].days.filter((bytes) => bytes > 0).length;
    cards.push({
      id: "site",
      tone: "orange",
      period: label,
      kicker: "The site you kept going back to",
      title: names.sites ? sites[0].name : "A secret",
      note: `${size(totalOf(sites[0]))} on ${online} ${online === 1 ? "day" : "days"}`,
      rows: names.sites
        ? sites.slice(1, 4).map((site) => ({ label: site.name, value: size(totalOf(site)) }))
        : undefined,
    });
  }
  cards.push(waysCard(detail, profile, label, percent, names, { server, direct }));
  cards.push({
    id: "summary",
    tone: "green",
    period: label,
    title: `My ${label}`,
    visual: {
      kind: "facts",
      rows: [
        { label: "Used", value: size(total) },
        ...(app && names.apps ? [{ label: "Top app", value: appTitle(app.name) }] : []),
        ...(sites.length > 0 && names.sites ? [{ label: "Top site", value: sites[0].name }] : []),
        { label: isYear ? "Biggest month" : "Biggest day", value: partName(best) },
        { label: "Busiest hour", value: clock },
        { label: "Through a server", value: percent },
      ],
    },
  });
  cards.unshift({
    id: "cover",
    tone: "green",
    period: label,
    title: `Your ${isYear ? "year" : "month"} online`,
    note: `${COUNTS[cards.length + 1]} cards, made on this computer. Nobody else has seen them.`,
    visual: { kind: "logo" },
  });
  return cards;
}

function change(now: number, was: number, name: string): string {
  const text = changeText(now, was);
  return text === "Same" ? `The same as ${name}.` : `${text} than ${name}.`;
}

function waysCard(
  detail: UsageDetail,
  profile: CoreProfile | null,
  period: string,
  percent: string,
  names: Names,
  sums: { server: number; direct: number },
): Card {
  const all = wayRows(detail.tags, profile);
  const isDirect = (way: { proxy_bytes: number; direct_bytes: number }) => way.direct_bytes > way.proxy_bytes;
  const groups = all.filter((way) => !isDirect(way));
  // Names of servers and groups are nobody else's business, so an image that
  // hides sites only says how much went which way.
  const open = names.sites && groups.length > 0;
  const shown = open ? groups.slice(0, groups.length > 3 ? 2 : 3) : [];
  const restBytes = groups.slice(shown.length).reduce((sum, way) => sum + totalOf(way), 0);
  const rows = open
    ? [
        ...shown.map((way) => ({ label: splitFlag(way.name).name, bytes: totalOf(way), direct: false })),
        ...(restBytes > 0 ? [{ label: "Others", bytes: restBytes, direct: false }] : []),
        {
          label: "Direct",
          bytes: all.filter(isDirect).reduce((sum, way) => sum + totalOf(way), 0),
          direct: true,
        },
      ]
    : [
        { label: "Through a server", bytes: sums.server, direct: false },
        { label: "Direct", bytes: sums.direct, direct: true },
      ];
  const parts = rows.filter((row) => row.bytes > 0);
  return {
    id: "ways",
    tone: "plain",
    period,
    kicker: "Through a server",
    title: percent,
    visual: { kind: "donut", parts },
    rows: parts.map((row, i) => ({
      label: row.label,
      value: size(row.bytes),
      dot: { direct: row.direct, step: row.direct ? 0 : i },
    })),
  };
}

/** One card to share a night. */
export function nightCard(night: NightDetail, now: Date, names: Names): Card {
  const { values } = nightLine(night, 40);
  return {
    id: "night",
    tone: "plain",
    period: nightTitle(night, now),
    kicker: "Without me",
    title: `My computer was online for ${onlineText(night)}`,
    note: `${night.apps} apps, ${night.sites} sites, ${size(night.bytes)}`,
    visual: { kind: "line", values, from: clockText(night.started_at), to: clockText(night.ended_at) },
    rows: names.apps
      ? night.list
          .filter((app) => app.name)
          .slice(0, 3)
          .map((app) => ({ label: appTitle(app.name), value: size(totalOf(app)), app: app.name }))
      : undefined,
  };
}

/** What a card is called where it can be picked. */
export const cardName = (card: Card): string =>
  card.id === "cover" ? "The first one" : [card.kicker, card.title].filter(Boolean).join(" ");
