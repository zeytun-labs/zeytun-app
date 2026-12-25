import { describe, expect, it } from "vitest";
import type { CoreProfile, UsageEntry } from "./types";
import {
  axisTicks,
  busiestText,
  canCompare,
  changeText,
  compareSpan,
  compareText,
  dayBars,
  daysSoFar,
  flowLayout,
  heatLevel,
  monthLabel,
  monthsSince,
  monthSpan,
  shareRoom,
  spreadOut,
  wayRows,
  weekHours,
} from "./usage-month";

const now = new Date(2026, 11, 25, 14, 30);
const december = { year: 2026, month: 11 };
const november = { year: 2026, month: 10 };
const at = (...args: [number, number, number, number?, number?]) =>
  Math.floor(new Date(args[0], args[1], args[2], args[3] ?? 0, args[4] ?? 0).getTime() / 1000);
const hourOf = (day: number, hour: number) => (at(2026, 11, day, hour) - at(2026, 11, 1)) / 3600;
const entry = (name: string, proxy: number, direct = 0, days: number[] = [], before = 0): UsageEntry => ({
  name,
  proxy_bytes: proxy,
  direct_bytes: direct,
  days,
  before,
});

describe("months", () => {
  it("runs from the user's first midnight to the next month's", () => {
    expect(monthSpan(december)).toEqual({ since: at(2026, 11, 1), until: at(2027, 0, 1) });
  });

  it("compares a running month only up to the same moment", () => {
    expect(compareSpan(december, now)).toEqual({ since: at(2026, 10, 1), until: at(2026, 10, 25, 14, 30) });
    expect(compareSpan(november, now)).toEqual({ since: at(2026, 9, 1), until: at(2026, 10, 1) });
    // February has no 31st.
    const march = compareSpan({ year: 2027, month: 2 }, new Date(2027, 2, 31, 10));
    expect(march.until).toBe(at(2027, 1, 28, 10));
  });

  it("lists months back to the first stored one", () => {
    expect(monthsSince(null, now)).toEqual([december]);
    const months = monthsSince(at(2026, 9, 31, 23), now);
    expect(months.map((month) => monthLabel(month, now))).toEqual(["December", "November", "October"]);
    expect(monthLabel({ year: 2025, month: 11 }, now)).toBe("December 2025");
    // A clock that was wrong once must not break the menu.
    expect(monthsSince(at(2030, 0, 1), now).length).toBeLessThan(3);
  });

  it("counts the days that have started", () => {
    expect(daysSoFar(december, now)).toBe(25);
    expect(daysSoFar(november, now)).toBe(30);
  });
});

describe("comparison", () => {
  it("says it in words", () => {
    expect(changeText(112, 100)).toBe("12% more");
    expect(changeText(97, 100)).toBe("3% less");
    expect(changeText(1001, 1000)).toBe("Same");
    expect(changeText(500, 100)).toBe("5 times more");
    expect(changeText(5, 0)).toBe("New");
    expect(compareText(112, 100, december, now)).toBe("12% more than this time in November");
    expect(compareText(100, 100, november, now)).toBe("The same as October");
    expect(compareText(5, 0, december, now)).toBeNull();
  });

  it("needs the whole month before", () => {
    const span = compareSpan(december, now);
    expect(canCompare(null, span)).toBe(false);
    expect(canCompare(at(2026, 10, 14), span)).toBe(false);
    expect(canCompare(at(2026, 10, 1, 9), span)).toBe(true);
  });
});

describe("days and hours", () => {
  const hours = [
    { index: hourOf(1, 0), proxy_bytes: 5, direct_bytes: 1 },
    { index: hourOf(18, 22), proxy_bytes: 40, direct_bytes: 8 },
    { index: hourOf(25, 22), proxy_bytes: 40, direct_bytes: 8 },
  ];

  it("puts every hour in its day", () => {
    const bars = dayBars(hours, december, now);
    expect(bars).toHaveLength(31);
    expect(bars[0]).toMatchObject({ server: 5, direct: 1, future: false });
    expect(bars[17]).toMatchObject({ server: 40, direct: 8 });
    expect(bars[24].future).toBe(false);
    expect(bars[25].future).toBe(true);
  });

  it("averages each hour of the week", () => {
    const grid = weekHours(hours, december, now);
    // Four Fridays so far.
    expect(grid[4][22]).toBe(96 / 4);
    expect(busiestText(grid)).toBe("Friday evening, around 22:00");
    expect(busiestText(weekHours([], december, now))).toBeNull();
  });

  it("shows anything used, however little", () => {
    expect([0, 0.001, 25, 45, 100].map((bytes) => heatLevel(bytes, 100))).toEqual([0, 1, 2, 3, 4]);
  });
});

it("picks round axis steps", () => {
  const labels = (max: number) => axisTicks(max).map((tick) => tick.label);
  expect(labels(6.4 * 1024 ** 3)).toEqual(["0", "3 GB", "6 GB", "9 GB"]);
  expect(labels(1.2 * 1024 ** 3)).toEqual(["0", "0.5 GB", "1 GB", "1.5 GB"]);
  expect(labels(1000 * 1024 ** 2)).toEqual(["0", "0.5 GB", "1 GB", "1.5 GB"]);
  for (const max of [0, 1, 700, 1023 * 1024, 3 * 1024 ** 3, 9e14]) {
    expect(axisTicks(max)[3].value).toBeGreaterThanOrEqual(max);
  }
});

const profile = {
  proxies: [{ tag: "n1", title: "Paris" }],
  policies: [
    { tag: "root-policy", name: "root" },
    { tag: "video", name: "Streaming" },
  ],
} as unknown as CoreProfile;

describe("groups", () => {
  it("names tags and joins the ones that are gone", () => {
    const rows = wayRows(
      [
        entry("gone-1", 10, 0, [10, 0]),
        entry("root-policy", 12),
        entry("direct", 0, 5),
        entry("n1", 4),
        entry("gone-2", 9, 0, [0, 9], 3),
      ],
      profile,
    );
    expect(rows.map((row) => [row.name, row.kind, row.proxy_bytes + row.direct_bytes])).toEqual([
      ["Other servers", "other", 19],
      ["Main group", "group", 12],
      ["Direct", "direct", 5],
      ["Paris", "server", 4],
    ]);
    expect(rows[0]).toMatchObject({ tags: ["gone-1", "gone-2"], days: [10, 9], before: 3 });
  });
});

describe("flows", () => {
  it("keeps small shares visible without growing", () => {
    const sizes = shareRoom([1000, 1, 0], 100, 5);
    expect(sizes).toEqual([90, 5, 5]);
    expect(shareRoom([1, 1], 4, 5)).toEqual([2, 2]);
    expect(shareRoom([], 100, 5)).toEqual([]);
  });

  it("moves labels apart but not out", () => {
    expect(spreadOut([10, 12, 95], 20, 100)).toEqual([10, 30, 90]);
    expect(spreadOut([90, 95, 98], 20, 100)).toEqual([50, 70, 90]);
  });

  it("joins the many small apps and fills both sides", () => {
    const apps = Array.from({ length: 9 }, (_, i) => entry(`App ${i}`, 100 - i));
    const flows = [
      ...apps.map((app) => ({ app: app.name, tag: "root-policy", bytes: app.proxy_bytes })),
      { app: "App 0", tag: "direct", bytes: 7 },
    ];
    const ways = wayRows([entry("root-policy", 864), entry("direct", 0, 7)], profile);
    const layout = flowLayout({ apps, flows }, ways, 300);
    expect(layout.apps.map((node) => node.name).at(-1)).toBe("4 others");
    expect(layout.apps).toHaveLength(6);
    expect(layout.ways.map((node) => node.direct)).toEqual([false, true]);
    for (const side of [layout.apps, layout.ways]) {
      const last = side[side.length - 1];
      expect(last.y + last.height).toBeCloseTo(300);
    }
    // Every bar is exactly filled by its ribbons.
    layout.ways.forEach((way, i) => {
      const sum = layout.ribbons.filter((r) => r.to === i).reduce((total, r) => total + r.h1, 0);
      expect(sum).toBeCloseTo(way.height);
    });
  });
});
