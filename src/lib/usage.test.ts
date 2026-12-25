import { describe, expect, it } from "vitest";
import { buildUsage, usageQuery } from "./usage";

const now = new Date(2026, 11, 25, 14, 30);

describe("usage", () => {
  it("starts today at the user's midnight, not UTC's", () => {
    const { sinceTs, bucketSecs } = usageQuery("today", now);
    expect(new Date(sinceTs * 1000).getHours()).toBe(0);
    expect(new Date(sinceTs * 1000).getDate()).toBe(25);
    expect(bucketSecs).toBe(3600);
  });

  it("fills every hour and keeps bars and totals equal", () => {
    const view = buildUsage(
      {
        buckets: [
          { index: 9, proxy_bytes: 100, direct_bytes: 20 },
          { index: 14, proxy_bytes: 5, direct_bytes: 0 },
        ],
        top_processes: [],
      },
      "today",
      now,
    );
    expect(view.bars).toHaveLength(24);
    expect(view.bars[9]).toMatchObject({ label: "09:00", server: 100, direct: 20 });
    expect(view.bars[14].future).toBe(false);
    expect(view.bars[15].future).toBe(true);
    expect(view).toMatchObject({ server: 105, direct: 20, total: 125 });
  });

  it("uses one bar per day of the month and survives no data", () => {
    const view = buildUsage(null, "month", now);
    expect(view.bars).toHaveLength(31);
    expect(view.bars[24]).toMatchObject({ label: "Dec 25", future: false });
    expect(view.total).toBe(0);
  });
});
