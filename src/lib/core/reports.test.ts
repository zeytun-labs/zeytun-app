import { describe, expect, it } from "vitest";
import {
  findings,
  nightCard,
  nightHint,
  nightLine,
  nightTitle,
  onlineText,
  periodSpan,
  readyOn,
  whenText,
  wrappedCards,
  wrappedPeriods,
} from "./reports";
import type { CoreProfile, NightApp, NightDetail, UsageDetail, UsageEntry } from "./types";

const now = new Date(2026, 11, 25, 9);
const ts = (...args: [number, number, number, number?, number?]) =>
  Math.floor(new Date(args[0], args[1], args[2], args[3] ?? 0, args[4] ?? 0).getTime() / 1000);
const MB = 1024 ** 2;
const GB = 1024 ** 3;

const app = (name: string, proxy: number, direct: number, first: number, last: number, more: Partial<NightApp> = {}) => ({
  name,
  proxy_bytes: proxy,
  direct_bytes: direct,
  sites: 3,
  top_site: "a.com",
  tag: "root-policy",
  first,
  last,
  peak: first,
  ...more,
});
const night: NightDetail = {
  id: 1,
  started_at: ts(2026, 11, 25, 1, 0),
  ended_at: ts(2026, 11, 25, 7, 0),
  apps: 3,
  sites: 9,
  bytes: 312 * MB,
  new_apps: ["curl", "Discord.app"],
  slot_secs: 300,
  slots: Array.from({ length: 66 }, (_, index) => ({ index, proxy_bytes: 1, direct_bytes: 1 })),
  list: [
    app("Steam", 186 * MB, 0, 27, 30, { peak: 28 }),
    app("Discord.app", 20 * MB, 0, 0, 71),
    app("curl", 0, MB, 0, 8, { sites: 1, tag: "direct", top_site: "raw.githubusercontent.com" }),
  ],
};

describe("nights", () => {
  it("names them after the evening they began", () => {
    expect(nightTitle(night, now)).toBe("Last night");
    const thursday = { started_at: ts(2026, 11, 24, 1, 12), ended_at: ts(2026, 11, 24, 7) };
    expect(nightTitle(thursday, now)).toBe("Wednesday night");
    expect(nightTitle({ started_at: ts(2026, 11, 23, 22), ended_at: ts(2026, 11, 24, 7) }, now)).toBe(
      "Wednesday night",
    );
    expect(nightTitle({ started_at: ts(2026, 11, 3, 1), ended_at: ts(2026, 11, 3, 7) }, now)).toBe("December 2");
  });

  it("says what happened", () => {
    expect(nightHint(night)).toBe("3 apps online, 2 new");
    expect(nightHint({ ...night, bytes: MB, new_apps: [] })).toBe("A quiet night");
    expect(onlineText(night)).toBe("6 hours");
    expect(onlineText({ ...night, slots: night.slots.slice(0, 8) })).toBe("40 minutes");
    // 6 h 28 min touches 79 slots of 5 minutes, which alone would be 6 h 35 min.
    const slots = Array.from({ length: 79 }, (_, index) => ({ index, proxy_bytes: 1, direct_bytes: 0 }));
    expect(onlineText({ started_at: 0, ended_at: 23_280, slot_secs: 300, slots })).toBe("6 hours");
  });

  it("says when each app was online", () => {
    expect(night.list.map((item) => whenText(item, night))).toEqual(["around 03:20", "all night", "until 01:45"]);
    expect(whenText(app("a", 1, 0, 40, 71), night)).toBe("from 04:20");
    expect(whenText(app("a", 1, 0, 20, 40), night)).toBe("02:40 to 04:25");
  });

  it("keeps every byte in the line", () => {
    const { values, step } = nightLine(night, 40);
    expect(values).toHaveLength(36);
    expect(step).toBe(600);
    expect(values.reduce((a, b) => a + b)).toBe(132);
  });

  it("finds new apps and the one that used the server most", () => {
    const found = findings(night, null);
    expect(found.map((item) => [item.app, item.action])).toEqual([
      ["curl", "rule"],
      ["Discord.app", "rule"],
      ["Steam", "direct"],
    ]);
    expect(found[0].text).toBe("raw.githubusercontent.com");
    expect(found[1].text).toBe("3 sites, through Main group");
    expect(findings({ ...night, new_apps: [], list: [] }, null)).toEqual([]);
  });

  it("can hide apps in an image", () => {
    expect(nightCard(night, now, { apps: true, sites: false }).rows).toHaveLength(3);
    expect(JSON.stringify(nightCard(night, now, { apps: false, sites: false }))).not.toContain("Steam");
  });
});

describe("wrapped", () => {
  it("lists finished months, and years", () => {
    const periods = wrappedPeriods(ts(2026, 9, 31, 23), now);
    expect(periods).toEqual([
      { kind: "month", month: { year: 2026, month: 10 } },
      { kind: "month", month: { year: 2026, month: 9 } },
      { kind: "year", year: 2026 },
    ]);
    expect(readyOn(periods[0])).toEqual(new Date(2026, 11, 1));
    expect(readyOn(periods[2])).toEqual(new Date(2026, 11, 31));
    expect(wrappedPeriods(null, now)).toEqual([]);
    expect(wrappedPeriods(ts(2026, 11, 2), now)).toEqual([{ kind: "year", year: 2026 }]);
  });

  const entry = (name: string, proxy: number, direct = 0): UsageEntry => ({
    name,
    proxy_bytes: proxy,
    direct_bytes: direct,
    days: [1, 0, 5],
    before: 0,
  });
  const november = { kind: "month", month: { year: 2026, month: 10 } } as const;
  const hour = (day: number, h: number) => (ts(2026, 10, day, h) - periodSpan(november).since) / 3600;
  const detail: UsageDetail = {
    first_ts: ts(2026, 9, 1),
    hours: [
      { index: hour(3, 22), proxy_bytes: 20 * GB, direct_bytes: 10 * GB },
      { index: hour(9, 8), proxy_bytes: 25 * GB, direct_bytes: 5 * GB },
      { index: hour(12, 22), proxy_bytes: 0, direct_bytes: 0 },
      { index: hour(20, 22), proxy_bytes: 0, direct_bytes: 3 * GB },
    ],
    before: 60 * GB,
    apps: [entry("Safari.app", 21 * GB), entry("Telegram", 9 * GB)],
    sites: [entry("1.1.1.1", 30 * GB), entry("youtube.com", 11 * GB), entry("private.example", GB)],
    tags: [entry("n1", 45 * GB), entry("direct", 0, 18 * GB)],
    flows: [],
    hosts: [],
  };
  const profile = { proxies: [{ tag: "n1", title: "🇫🇷 My home server" }], policies: [] } as unknown as CoreProfile;
  const cards = (names?: { apps: boolean; sites: boolean }) =>
    wrappedCards(detail, november, { profile, now, comparable: true, names });

  it("tells the month in seven cards", () => {
    const all = cards();
    expect(all.map((card) => card.id)).toEqual(["cover", "total", "app", "hour", "site", "ways", "summary"]);
    expect(all[0].note).toMatch(/^Seven cards/);
    expect(all[1]).toMatchObject({ title: "63 GB", note: "That is 2.1 GB every day.", caption: "5% more than October." });
    expect(all[2]).toMatchObject({ title: "Safari", note: "21 GB, a third of everything you used." });
    expect(all[3]).toMatchObject({ title: "Night owl", visual: { best: 22 } });
    expect(all[4]).toMatchObject({ title: "youtube.com", note: "11 GB on 2 days" });
    expect(all[5]).toMatchObject({ title: "71%" });
    expect(all[6].title).toBe("My November");
  });

  it("never puts a hidden name in an image", () => {
    const text = JSON.stringify(cards({ apps: false, sites: false }));
    for (const name of ["Safari", "Telegram", "youtube", "private", "home server"]) expect(text).not.toContain(name);
    expect(JSON.stringify(cards({ apps: true, sites: false }))).toContain("Safari");
  });

  it("leaves out what it doesn't know", () => {
    const few = wrappedCards({ ...detail, sites: [], apps: [] }, november, { profile, now, comparable: false });
    expect(few.map((card) => card.id)).toEqual(["cover", "total", "hour", "ways", "summary"]);
    expect(few[0].note).toMatch(/^Five cards/);
    expect(few[1].caption).toBe("November 3 was your biggest day.");
    expect(wrappedCards({ ...detail, hours: [] }, november, { profile, now, comparable: true })).toEqual([]);
  });
});
