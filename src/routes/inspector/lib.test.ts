import { describe, expect, test } from "vitest";
import type { ConnDto, InspectorSnapshot } from "$lib/core/types";
import { RECENT_CAP, mergeRecent, type RecentState } from "./lib";

const row = (id: string): ConnDto => ({
  id,
  status: "completed",
  policy: "direct",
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
