import type { UsageReport } from "$lib/core/types";

export type UsagePeriod = "today" | "month";

export type UsageBar = {
  /** "14:00" or "Dec 25". */
  label: string;
  server: number;
  direct: number;
  /** Has not happened yet. */
  future: boolean;
};

export type UsageView = {
  bars: UsageBar[];
  server: number;
  direct: number;
  total: number;
};

const HOUR = 3600;
const DAY = 24 * HOUR;

/** Start of the period on the user's own clock, and how wide each bar is. */
export function usageQuery(period: UsagePeriod, now = new Date()) {
  const start =
    period === "today"
      ? new Date(now.getFullYear(), now.getMonth(), now.getDate())
      : new Date(now.getFullYear(), now.getMonth(), 1);
  return {
    sinceTs: Math.floor(start.getTime() / 1000),
    bucketSecs: period === "today" ? HOUR : DAY,
  };
}

/** One bar per hour or day of the period, including the empty ones. */
export function buildUsage(
  report: UsageReport | null,
  period: UsagePeriod,
  now = new Date(),
): UsageView {
  const { sinceTs, bucketSecs } = usageQuery(period, now);
  const count =
    period === "today"
      ? 24
      : new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
  const current = Math.floor((now.getTime() / 1000 - sinceTs) / bucketSecs);
  const bars: UsageBar[] = Array.from({ length: count }, (_, i) => ({
    label:
      period === "today"
        ? `${String(i).padStart(2, "0")}:00`
        : new Date(now.getFullYear(), now.getMonth(), i + 1).toLocaleDateString(
            "en-US",
            { month: "short", day: "numeric" },
          ),
    server: 0,
    direct: 0,
    future: i > current,
  }));

  let server = 0;
  let direct = 0;
  for (const bucket of report?.buckets ?? []) {
    server += bucket.proxy_bytes;
    direct += bucket.direct_bytes;
    // A clock change can push the last hour past the end; keep it in the total.
    const bar = bars[Math.min(bucket.index, count - 1)];
    bar.server += bucket.proxy_bytes;
    bar.direct += bucket.direct_bytes;
  }
  return { bars, server, direct, total: server + direct };
}
