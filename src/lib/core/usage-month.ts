import { DEFAULT_POLICY_TAG } from "./constants";
import { groupName } from "./groups";
import type { CoreProfile, UsageBucket, UsageDetail, UsageEntry, UsageSpan } from "./types";

// ---- Months, on the user's own clock ----

/** `month` counts from 0, like `Date`. */
export type Month = { year: number; month: number };

export const monthOf = (at: Date): Month => ({ year: at.getFullYear(), month: at.getMonth() });
export const monthKey = ({ year, month }: Month) => `${year}-${month}`;
export const sameMonth = (a: Month, b: Month) => a.year === b.year && a.month === b.month;

const startOf = ({ year, month }: Month) => new Date(year, month, 1);
const secs = (at: Date) => Math.floor(at.getTime() / 1000);
export const daysIn = ({ year, month }: Month) => new Date(year, month + 1, 0).getDate();
const monthBefore = ({ year, month }: Month): Month => monthOf(new Date(year, month - 1, 1));

export const monthName = (month: Month) => startOf(month).toLocaleDateString("en-US", { month: "long" });

/** The year is only worth its space when it isn't this one. */
export const monthLabel = (month: Month, now: Date) =>
  month.year === now.getFullYear() ? monthName(month) : `${monthName(month)} ${month.year}`;

/** Days that have started: 25 on December 25, all of them for an older month. */
export const daysSoFar = (month: Month, now: Date) =>
  sameMonth(month, monthOf(now)) ? now.getDate() : daysIn(month);

export const monthSpan = (month: Month): UsageSpan => ({
  since: secs(startOf(month)),
  until: secs(new Date(month.year, month.month + 1, 1)),
});

/**
 * What a month is compared with: the one before. While a month still runs, only
 * up to the same day and time, or its first weeks would always look like less.
 */
export function compareSpan(month: Month, now: Date): UsageSpan {
  const before = monthBefore(month);
  const { since, until } = monthSpan(before);
  if (!sameMonth(month, monthOf(now))) return { since, until };
  const day = Math.min(now.getDate(), daysIn(before));
  const at = new Date(before.year, before.month, day, now.getHours(), now.getMinutes());
  return { since, until: Math.min(secs(at), until) };
}

/** From this month back to the first one with something stored. */
export function monthsSince(firstTs: number | null, now: Date): Month[] {
  const months = [monthOf(now)];
  const first = firstTs === null ? months[0] : monthOf(new Date(firstTs * 1000));
  while (monthKey(months[months.length - 1]) !== monthKey(first) && months.length < 120) {
    months.push(monthBefore(months[months.length - 1]));
    const last = months[months.length - 1];
    if (last.year < first.year) break;
  }
  return months;
}

// ---- More or less than before ----

/** Whether the compared month was stored from its first day on. */
export const canCompare = (firstTs: number | null, before: UsageSpan) =>
  firstTs !== null && firstTs < before.since + 24 * 3600;

/** "12% more", "3% less", "Same", "New". */
export function changeText(now: number, before: number): string {
  if (before <= 0) return now > 0 ? "New" : "Same";
  const change = Math.round((now / before - 1) * 100);
  if (change === 0) return "Same";
  if (change >= 200) return `${Math.round(now / before)} times more`;
  return change > 0 ? `${change}% more` : `${-change}% less`;
}

export function compareText(now: number, before: number, month: Month, today: Date): string | null {
  if (before <= 0) return null;
  const change = changeText(now, before);
  const name = monthName(monthBefore(month));
  const when = sameMonth(month, monthOf(today)) ? `this time in ${name}` : name;
  return change === "Same" ? `The same as ${when}` : `${change} than ${when}`;
}

// ---- Days and hours ----

export type DayBar = { date: Date; server: number; direct: number; future: boolean };

export function dayBars(hours: readonly UsageBucket[], month: Month, now: Date): DayBar[] {
  const { since } = monthSpan(month);
  const today = daysSoFar(month, now);
  const bars = Array.from({ length: daysIn(month) }, (_, i) => ({
    date: new Date(month.year, month.month, i + 1),
    server: 0,
    direct: 0,
    future: i >= today,
  }));
  for (const hour of hours) {
    // Through `Date`, because a day is not always 24 hours long.
    const bar = bars[new Date((since + hour.index * 3600) * 1000).getDate() - 1];
    bar.server += hour.proxy_bytes;
    bar.direct += hour.direct_bytes;
  }
  return bars;
}

export const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;
const WEEKDAY_NAMES = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const weekdayOf = (at: Date) => (at.getDay() + 6) % 7;

/**
 * Usual bytes for each hour of the week, Monday first. The average, because a
 * month has five of some weekdays and four of the others.
 */
export function weekHours(hours: readonly UsageBucket[], month: Month, now: Date): number[][] {
  const { since } = monthSpan(month);
  const grid = WEEKDAYS.map(() => new Array<number>(24).fill(0));
  for (const hour of hours) {
    const at = new Date((since + hour.index * 3600) * 1000);
    grid[weekdayOf(at)][at.getHours()] += hour.proxy_bytes + hour.direct_bytes;
  }
  const seen = WEEKDAYS.map(() => 0);
  for (let day = 1; day <= daysSoFar(month, now); day++) {
    seen[weekdayOf(new Date(month.year, month.month, day))]++;
  }
  return grid.map((row, i) => row.map((bytes) => (seen[i] > 0 ? bytes / seen[i] : 0)));
}

/** 0 for nothing, then 1 to 4. The power keeps one huge hour from hiding the rest. */
export const heatLevel = (bytes: number, peak: number) =>
  bytes <= 0 || peak <= 0 ? 0 : Math.max(1, Math.ceil((bytes / peak) ** 0.75 * 4));

const clock = (hour: number) => `${String(hour).padStart(2, "0")}:00`;

/** "Friday evening, around 22:00" */
export function busiestText(grid: readonly (readonly number[])[]): string | null {
  let best = { day: 0, hour: 0, bytes: 0 };
  grid.forEach((row, day) =>
    row.forEach((bytes, hour) => {
      if (bytes > best.bytes) best = { day, hour, bytes };
    }),
  );
  if (best.bytes === 0) return null;
  const { day, hour } = best;
  const part = hour < 5 ? "after midnight" : hour < 12 ? "morning" : hour < 17 ? "afternoon" : "evening";
  return `${WEEKDAY_NAMES[day]} ${part}, around ${clock(hour)}`;
}

// ---- Axis ----

/** Three even steps with round numbers, the last one not under `max`. */
export function axisTicks(max: number): { value: number; label: string }[] {
  const units = ["B", "KB", "MB", "GB", "TB"];
  const wanted = Math.max(max, 3) / 3;
  let unit = Math.min(units.length - 1, Math.floor(Math.log(Math.max(max, 1)) / Math.log(1024)));
  const nice = (value: number) => {
    const ten = 10 ** Math.floor(Math.log10(value));
    // A hair of room, or 0.3 / 0.1 asks for the next step.
    return ten * [1, 2, 3, 5, 10].find((step) => step * ten >= value * (1 - 1e-9))!;
  };
  let step = nice(wanted / 1024 ** unit);
  if (step * 3 >= 1024 && unit < units.length - 1) step = nice(wanted / 1024 ** ++unit);
  return [0, 1, 2, 3].map((i) => ({
    value: i * step * 1024 ** unit,
    label: i === 0 ? "0" : `${parseFloat((i * step).toFixed(2))} ${units[unit]}`,
  }));
}

// ---- Groups ----

export type WayRow = Omit<UsageEntry, "name"> & {
  id: string;
  /** Every stored tag this row stands for. */
  tags: string[];
  name: string;
  kind: "group" | "server" | "direct" | "other";
};

const OTHER = "Other servers";

/** What people call the place a stored tag names. */
export function wayName(profile: CoreProfile | null, tag: string): Pick<WayRow, "name" | "kind"> {
  if (tag === "direct") return { name: "Direct", kind: "direct" };
  if (tag === "block") return { name: "Blocked", kind: "other" };
  const group = profile?.policies.find((policy) => policy.tag === tag);
  if (group || tag === DEFAULT_POLICY_TAG) {
    return { name: groupName(group ?? { tag, name: "" }), kind: "group" };
  }
  const server = profile?.proxies.find((proxy) => proxy.tag === tag);
  return server ? { name: server.title || server.tag, kind: "server" } : { name: OTHER, kind: "other" };
}

/** Stored tags as rows. Deleted servers are only numbers now, so they share one. */
export function wayRows(entries: readonly UsageEntry[], profile: CoreProfile | null): WayRow[] {
  const rows = new Map<string, WayRow>();
  for (const { name: tag, ...entry } of entries) {
    const way = wayName(profile, tag);
    const key = way.kind === "other" ? way.name : tag;
    const row = rows.get(key);
    if (!row) {
      rows.set(key, { id: key, ...entry, days: [...entry.days], tags: [tag], ...way });
      continue;
    }
    row.tags.push(tag);
    row.proxy_bytes += entry.proxy_bytes;
    row.direct_bytes += entry.direct_bytes;
    row.before += entry.before;
    entry.days.forEach((bytes, i) => (row.days[i] = (row.days[i] ?? 0) + bytes));
  }
  return [...rows.values()].sort((a, b) => totalOf(b) - totalOf(a));
}

export const totalOf = (entry: Pick<UsageEntry, "proxy_bytes" | "direct_bytes">) =>
  entry.proxy_bytes + entry.direct_bytes;

// ---- Where it goes ----

/** Sizes that add up to `room`, none under `least`, so small ones stay visible. */
export function shareRoom(values: readonly number[], room: number, least: number): number[] {
  const sizes = new Array<number>(values.length).fill(0);
  let open = values.map((_, i) => i);
  let left = room;
  // Each round fixes the ones that are too small; the others share the rest.
  for (;;) {
    const sum = open.reduce((total, i) => total + values[i], 0);
    const small = open.filter((i) => sum <= 0 || (values[i] / sum) * left < least);
    if (small.length === 0 || small.length === open.length) {
      for (const i of open) sizes[i] = sum > 0 && small.length === 0 ? (values[i] / sum) * left : left / open.length;
      return sizes;
    }
    for (const i of small) {
      sizes[i] = least;
      left -= least;
    }
    open = open.filter((i) => !small.includes(i));
  }
}

/** Centers moved apart until they are `gap` from each other, inside `room`. */
export function spreadOut(centers: readonly number[], gap: number, room: number): number[] {
  const spots = [...centers];
  for (let i = 0; i < spots.length; i++) {
    spots[i] = Math.max(spots[i], i === 0 ? gap / 2 : spots[i - 1] + gap);
  }
  for (let i = spots.length - 1; i >= 0; i--) {
    spots[i] = Math.min(spots[i], i === spots.length - 1 ? room - gap / 2 : spots[i + 1] - gap);
  }
  return spots;
}

export type FlowNode = {
  key: string;
  name: string;
  bytes: number;
  direct: boolean;
  /** How many apps or groups a row stands for when they don't fit. */
  rest: number;
  y: number;
  height: number;
  labelY: number;
};
export type FlowRibbon = {
  key: string;
  from: number;
  to: number;
  direct: boolean;
  y0: number;
  h0: number;
  y1: number;
  h1: number;
};

export const REST = "\0rest";
const MAX_APPS = 5;
const MAX_WAYS = 4;

export function flowLayout(
  detail: Pick<UsageDetail, "apps" | "flows">,
  ways: readonly WayRow[],
  height: number,
): { apps: FlowNode[]; ways: FlowNode[]; ribbons: FlowRibbon[] } {
  const bytes = new Map<string, number>();
  const wayOfTag = new Map<string, number>();
  // One more fits when it would be alone in "others".
  const cut = (count: number, max: number) => (count <= max + 1 ? count : max);
  const appCount = cut(detail.apps.length, MAX_APPS);
  const wayCount = cut(ways.length, MAX_WAYS);
  ways.forEach((way, i) => way.tags.forEach((tag) => wayOfTag.set(tag, Math.min(i, wayCount))));
  const appAt = new Map(detail.apps.slice(0, appCount).map((app, i) => [app.name, i]));
  for (const flow of detail.flows) {
    const to = wayOfTag.get(flow.tag);
    if (to === undefined) continue;
    const key = `${appAt.get(flow.app) ?? appCount} ${to}`;
    bytes.set(key, (bytes.get(key) ?? 0) + flow.bytes);
  }

  const place = (
    nodes: Pick<FlowNode, "key" | "name" | "direct" | "rest">[],
    side: 0 | 1,
    gap: number,
    labelGap: number,
  ): FlowNode[] => {
    const sums = nodes.map((_, i) => {
      let sum = 0;
      for (const [key, value] of bytes) if (Number(key.split(" ")[side]) === i) sum += value;
      return sum;
    });
    const heights = shareRoom(sums, Math.max(0, height - gap * (nodes.length - 1)), 4);
    let y = 0;
    const placed = nodes.map((node, i) => {
      const at = y;
      y += heights[i] + gap;
      return { ...node, bytes: sums[i], y: at, height: heights[i], labelY: 0 };
    });
    const labels = spreadOut(placed.map((node) => node.y + node.height / 2), labelGap, height);
    return placed.map((node, i) => ({ ...node, labelY: labels[i] }));
  };

  const restApps = detail.apps.length - appCount;
  const restWays = ways.length - wayCount;
  const isDirect = (row: Pick<UsageEntry, "proxy_bytes" | "direct_bytes">) => row.direct_bytes > row.proxy_bytes;
  const left = place(
    [
      ...detail.apps.slice(0, appCount).map((app) => ({ key: app.name, name: app.name, direct: false, rest: 0 })),
      ...(restApps > 0 ? [{ key: REST, name: `${restApps} others`, direct: false, rest: restApps }] : []),
    ],
    0,
    14,
    28,
  );
  const right = place(
    [
      ...ways.slice(0, wayCount).map((way) => ({ key: way.id, name: way.name, direct: isDirect(way), rest: 0 })),
      ...(restWays > 0 ? [{ key: REST, name: `${restWays} others`, direct: false, rest: restWays }] : []),
    ],
    1,
    16,
    40,
  );

  const outY = left.map((node) => node.y);
  const inY = right.map((node) => node.y);
  const ribbons: FlowRibbon[] = [];
  left.forEach((app, from) =>
    right.forEach((way, to) => {
      const value = bytes.get(`${from} ${to}`) ?? 0;
      if (value <= 0) return;
      const h0 = (value / app.bytes) * app.height;
      const h1 = (value / way.bytes) * way.height;
      ribbons.push({ key: `${app.key} ${way.key}`, from, to, direct: way.direct, y0: outY[from], h0, y1: inY[to], h1 });
      outY[from] += h0;
      inY[to] += h1;
    }),
  );
  return { apps: left, ways: right, ribbons };
}
