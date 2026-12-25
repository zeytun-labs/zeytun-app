import { describe, expect, it } from "vitest";
import { rowWindow } from "./row-window";

const base = { rowHeight: 45, viewportHeight: 450, overscan: 5 };

describe("rowWindow", () => {
  it("renders only the visible rows plus overscan at the top", () => {
    expect(rowWindow({ ...base, total: 160, scrollTop: 0 })).toEqual({ start: 0, end: 21 });
  });

  it("covers the whole viewport at every scroll position", () => {
    for (let scrollTop = 0; scrollTop <= 160 * 45 - 450; scrollTop += 7) {
      const { start, end } = rowWindow({ ...base, total: 160, scrollTop });
      expect(start * 45).toBeLessThanOrEqual(scrollTop);
      expect(end * 45).toBeGreaterThanOrEqual(scrollTop + 450);
    }
  });

  it("renders everything when the list is short", () => {
    expect(rowWindow({ ...base, total: 6, scrollTop: 0 })).toEqual({ start: 0, end: 6 });
    expect(rowWindow({ ...base, total: 0, scrollTop: 0 })).toEqual({ start: 0, end: 0 });
  });

  it("still shows rows when a filter shortens a scrolled list", () => {
    expect(rowWindow({ ...base, total: 30, scrollTop: 6000 })).toEqual({ start: 9, end: 30 });
  });

  it("treats a header above the first row as the top", () => {
    expect(rowWindow({ ...base, total: 160, scrollTop: -32 }).start).toBe(0);
  });
});
