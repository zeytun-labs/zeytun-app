import { goto } from "$app/navigation";
import { rulesView } from "$lib/components/rules/view.svelte";
import { coreGetUsageDetail, nightReportList } from "$lib/core/api";
import { appTitle } from "$lib/core/connections";
import type { Period } from "$lib/core/reports";
import type { RuleMatch } from "$lib/core/rules";
import { splitFlag } from "$lib/core/server-view";
import type { NightRow, UsageDetail, UsageEntry } from "$lib/core/types";
import { canCompare, compareSpan, monthOf, monthSpan, sameMonth, totalOf, wayRows, type Month, type WayRow } from "$lib/core/usage-month";
import { profileStore } from "$lib/stores/profile.svelte";

export type UsageTab = "overview" | "apps" | "sites" | "groups" | "reports";
export type UsageList = Exclude<UsageTab, "overview" | "reports">;

/** A report that fills the page. */
export type Report = { kind: "night"; id: number } | { kind: "wrapped"; period: Period };

/** One line of a list, whatever it is about. */
export type UsageRow = {
  id: string;
  title: string;
  server: number;
  direct: number;
  days: number[];
  before: number;
  /** Only for groups. */
  way?: WayRow;
};

export type UsageData = {
  month: Month;
  /** When it was read; days and hours after this are still to come. */
  at: Date;
  detail: UsageDetail;
  /** Whether the month before was stored completely. */
  comparable: boolean;
};

const toRow = (entry: Omit<UsageEntry, "name">, id: string, title: string): UsageRow => ({
  id,
  title,
  server: entry.proxy_bytes,
  direct: entry.direct_bytes,
  days: entry.days,
  before: entry.before,
});

export const appRowsOf = (detail: UsageDetail) =>
  detail.apps.map((app) => toRow(app, app.name, appTitle(app.name)));
export const siteRowsOf = (entries: readonly UsageEntry[]) =>
  entries.map((site) => toRow(site, site.name, site.name || "Unknown website"));
export const groupRowsOf = (ways: readonly WayRow[]) =>
  ways.map((way) => ({ ...toRow(way, way.id, splitFlag(way.name).name), way }));

/** State shared by the Usage page and its parts. */
class UsageView {
  tab = $state<UsageTab>("overview");
  /** null follows the calendar, so the page is right after midnight too. */
  month = $state.raw<Month | null>(null);
  query = $state("");
  picked = $state<Record<UsageList, string | null>>({ apps: null, sites: null, groups: null });

  report = $state.raw<Report | null>(null);
  nights = $state.raw<NightRow[]>([]);
  /** Bytes of finished months and years, by `periodKey`. */
  totals = $state.raw<ReadonlyMap<string, number>>(new Map());

  data = $state.raw<UsageData | null>(null);
  failed = $state(false);

  ways = $derived(this.data ? wayRows(this.data.detail.tags, profileStore.profile) : []);
  total = $derived(this.data ? this.data.detail.apps.reduce((sum, app) => sum + totalOf(app), 0) : 0);

  show(tab: UsageTab, id: string | null = null) {
    this.tab = tab;
    this.query = "";
    if (tab !== "overview" && tab !== "reports" && id !== null) this.picked[tab] = id;
  }

  /** null goes back to the list of reports. */
  openReport(report: Report | null) {
    this.show("reports");
    this.report = report;
  }

  async loadNights() {
    try {
      this.nights = await nightReportList();
    } catch (error) {
      console.error("Failed to read the nights:", error);
    }
  }

  async load(month: Month | null, isCurrent: () => boolean) {
    const at = new Date();
    const wanted = month ?? monthOf(at);
    const before = compareSpan(wanted, at);
    try {
      const detail = await coreGetUsageDetail(monthSpan(wanted), before);
      if (!isCurrent()) return;
      this.data = { month: wanted, at, detail, comparable: canCompare(detail.first_ts, before) };
      this.failed = false;
    } catch (error) {
      if (!isCurrent()) return;
      console.error("Failed to read usage:", error);
      this.failed = true;
      // Old numbers may stay, but never under another month's name.
      if (this.data && !sameMonth(this.data.month, wanted)) this.data = null;
    }
  }

  newRule(match: RuleMatch, outbound?: string) {
    rulesView.hand("rules", { kind: "new", match, outbound });
    void goto("/rule");
  }
}

export const usageView = new UsageView();
