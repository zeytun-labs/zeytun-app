<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon } from "@hugeicons/core-free-icons";
  import { ruleForApp } from "$lib/components/activity/view.svelte";
  import SiteIcon from "$lib/components/activity/site-icon.svelte";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { coreGetUsageDetail } from "$lib/core/api";
  import { siteMatch } from "$lib/core/connections";
  import { splitFlag } from "$lib/core/server-view";
  import type { UsageDetail } from "$lib/core/types";
  import { dayBars, daysSoFar, monthLabel, monthSpan, totalOf, wayRows } from "$lib/core/usage-month";
  import { dashboardStore } from "$lib/stores/dashboardStore.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { formatBytes } from "$lib/utils";
  import DayLine from "./day-line.svelte";
  import Donut from "./donut.svelte";
  import SplitBar from "./split-bar.svelte";
  import {
    appRowsOf,
    siteRowsOf,
    usageView as view,
    type UsageData,
    type UsageList,
    type UsageRow,
  } from "./view.svelte";
  import WayIcon from "./way-icon.svelte";

  let { tab, row, data }: { tab: UsageList; row: UsageRow; data: UsageData } = $props();

  let detail = $state.raw<UsageDetail | null>(null);
  let failed = $state(false);
  let shownFor = "";
  $effect(() => {
    const filter =
      tab === "apps" ? { app: row.id } : tab === "sites" ? { site: row.id } : { tags: row.way?.tags ?? [] };
    const wanted = JSON.stringify([filter, data.month]);
    // A refresh keeps the old numbers until the new ones are here.
    if (shownFor !== wanted) detail = null;
    let cancelled = false;
    coreGetUsageDetail(monthSpan(data.month), null, filter).then(
      (next) => {
        if (cancelled) return;
        detail = next;
        shownFor = wanted;
        failed = false;
      },
      (error) => {
        if (cancelled) return;
        console.error("Failed to read usage:", error);
        failed = true;
      },
    );
    return () => (cancelled = true);
  });

  const bars = $derived(
    detail ? dayBars(detail.hours, data.month, data.at).slice(0, daysSoFar(data.month, data.at)) : [],
  );
  const parts = $derived(
    wayRows(detail?.tags ?? [], profileStore.profile).map((way) => ({
      name: splitFlag(way.name).name,
      bytes: totalOf(way),
      direct: way.direct_bytes > way.proxy_bytes,
    })),
  );
  // Too many slices can't be told apart.
  const slices = $derived(
    parts.length <= 4
      ? parts
      : [
          ...parts.slice(0, 3),
          {
            name: `${parts.length - 3} others`,
            bytes: parts.slice(3).reduce((sum, part) => sum + part.bytes, 0),
            direct: false,
          },
        ],
  );
  const apps = $derived(detail && tab !== "apps" ? appRowsOf(detail).slice(0, 5) : []);
  const sites = $derived(
    detail ? siteRowsOf(tab === "sites" ? detail.hosts : detail.sites).slice(0, tab === "groups" ? 5 : 6) : [],
  );

  // The lists are cut at some length; what isn't in them can't be opened there.
  const inLists = $derived<Partial<Record<UsageList, Set<string>>>>({
    apps: new Set(data.detail.apps.map((app) => app.name)),
    sites: new Set(data.detail.sites.map((site) => site.name)),
  });

  const path = $derived(dashboardStore.processes.find((app) => app.name === row.id)?.path ?? "");
  const match = $derived(
    tab === "apps" ? ruleForApp(row.id, path) : tab === "sites" && row.id ? siteMatch(row.id) : null,
  );
</script>

{#snippet list(title: string, rows: UsageRow[], target: UsageList | null)}
  {@const top = rows[0].server + rows[0].direct}
  <div>
    <h3 class="mb-1.5 text-[13px] font-medium">{title}</h3>
    <ul>
      {#each rows as item (item.id)}
        {@const to = target && inLists[target]?.has(item.id) ? target : null}
        <li>
          <svelte:element
            this={to ? "button" : "div"}
            type={to ? "button" : undefined}
            role={to ? undefined : "presentation"}
            class="focus-visible:ring-ring block w-full rounded-lg py-1.5 text-start outline-none focus-visible:ring-2"
            onclick={to ? () => view.show(to, item.id) : undefined}
          >
            <span class="mb-1.5 flex items-center gap-3 text-[13px] leading-4.5">
              <span class="min-w-0 flex-1 truncate" title={item.title}>{item.title}</span>
              <span class="shrink-0 font-medium tabular-nums">{formatBytes(item.server + item.direct)}</span>
            </span>
            <SplitBar server={item.server} direct={item.direct} {top} />
          </svelte:element>
        </li>
      {/each}
    </ul>
  </div>
{/snippet}

<Panel
  swap="{tab} {row.id}"
  title={row.title}
  subtitle="{formatBytes(row.server + row.direct)} in {monthLabel(data.month, data.at)}"
  footer={tab === "groups" ? undefined : footer}
>
  {#snippet icon()}
    {#if tab === "apps"}
      <ProcessIcon name={row.id} {path} class="size-10 shrink-0" />
    {:else if row.way}
      <WayIcon way={row.way} large />
    {:else}
      <SiteIcon site={row.id} />
    {/if}
  {/snippet}

  {#if detail && bars.length > 0}
    <DayLine {bars} direct={row.direct > row.server} />
    {#if tab !== "groups" && slices.length > 0}
      <div>
        <h3 class="mb-2.5 text-[13px] font-medium">Where it went</h3>
        <Donut parts={slices} />
      </div>
    {/if}
    {#if apps.length > 0}{@render list("Apps", apps, "apps")}{/if}
    {#if sites.length > 0}
      {@render list(tab === "sites" ? "Addresses" : "Sites", sites, tab === "sites" ? null : "sites")}
    {/if}
  {:else if failed}
    <p class="text-muted-foreground py-10 text-center text-[13px]">Couldn't read this. Zeytun tries again by itself.</p>
  {/if}
</Panel>

{#snippet footer()}
  {#if match}
    <Button size="lg" class="min-w-0" onclick={() => view.newRule(match)}>
      <HugeiconsIcon icon={Add01Icon} />
      <span class="truncate">Make a rule for {row.title}</span>
    </Button>
  {:else}
    <p class="text-muted-foreground text-center text-xs leading-4.5">
      {tab === "apps" && row.id !== "System"
        ? "Open the app to make a rule for it."
        : `Zeytun can't tell which ${tab === "apps" ? "app" : "website"} this was, so it can't have a rule.`}
    </p>
  {/if}
{/snippet}
