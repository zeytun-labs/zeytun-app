<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ChartColumnIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import * as Tabs from "$lib/components/ui/tabs";
  import DetailPanel from "$lib/components/usage/detail-panel.svelte";
  import MonthPicker from "$lib/components/usage/month-picker.svelte";
  import Overview from "$lib/components/usage/overview.svelte";
  import NightPage from "$lib/components/usage/reports/night-page.svelte";
  import ReportSettings from "$lib/components/usage/reports/report-settings.svelte";
  import ReportsTab from "$lib/components/usage/reports/reports-tab.svelte";
  import WrappedPage from "$lib/components/usage/reports/wrapped-page.svelte";
  import UsageListTab from "$lib/components/usage/usage-list.svelte";
  import {
    appRowsOf,
    groupRowsOf,
    siteRowsOf,
    usageView as view,
    type UsageTab,
  } from "$lib/components/usage/view.svelte";
  import { monthLabel } from "$lib/core/usage-month";
  import { profileStore } from "$lib/stores/profile.svelte";

  const REFRESH_MS = 60_000;

  const TABS: { id: UsageTab; label: string; search: string }[] = [
    { id: "overview", label: "Overview", search: "" },
    { id: "apps", label: "Apps", search: "Search apps" },
    { id: "sites", label: "Sites", search: "Search sites" },
    { id: "groups", label: "Groups", search: "Search groups" },
    { id: "reports", label: "Reports", search: "" },
  ];

  onMount(() => {
    view.query = "";
    void profileStore.load().catch((error) => console.error("Failed to load profile:", error));
    void view.loadNights();
    const listening = listen("night-reports-changed", () => void view.loadNights());
    return () => {
      view.report = null;
      void listening.then((stop) => stop());
    };
  });

  $effect(() => {
    const month = view.month;
    let cancelled = false;
    let busy = false;
    const load = async () => {
      if (document.hidden || busy) return;
      busy = true;
      await view.load(month, () => !cancelled);
      busy = false;
    };
    void load();
    // A month that is over does not change any more, but a failed read is tried again.
    const timer = setInterval(() => (month === null || view.failed) && void load(), REFRESH_MS);
    const onVisibility = () => month === null && void load();
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      cancelled = true;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  });

  const data = $derived(view.data);
  const list = $derived(view.tab === "overview" || view.tab === "reports" ? null : view.tab);
  const rows = $derived.by(() => {
    if (!data || !list) return [];
    if (list === "groups") return groupRowsOf(view.ways);
    return list === "apps" ? appRowsOf(data.detail) : siteRowsOf(data.detail.sites);
  });
  const selected = $derived(list ? (rows.find((row) => row.id === view.picked[list]) ?? rows[0]) : undefined);
</script>

{#snippet header(month: boolean)}
  <div class="flex shrink-0 items-center justify-between gap-3" data-tauri-drag-region>
    <div class="flex min-w-0 items-center gap-5" data-tauri-drag-region>
      <h1 class="text-xl font-semibold tracking-tight">Usage</h1>
      <Tabs.Root value={view.tab} onValueChange={(value) => view.show(value as UsageTab)}>
        <Tabs.List class="h-8.5!" aria-label="What to show">
          {#each TABS as tab (tab.id)}
            <Tabs.Trigger value={tab.id} class="px-3 text-xs">{tab.label}</Tabs.Trigger>
          {/each}
        </Tabs.List>
      </Tabs.Root>
    </div>
    {#if month}<MonthPicker />{/if}
  </div>
{/snippet}

{#snippet overviewHeader()}{@render header(true)}{/snippet}

{#if view.report?.kind === "night"}
  <NightPage id={view.report.id} />
{:else if view.report?.kind === "wrapped"}
  <WrappedPage period={view.report.period} />
{:else if view.tab === "reports"}
  <div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
    <HomeCard label="Reports" class="h-full min-h-0 flex-1 overflow-hidden">
      <div class="shrink-0 px-6 pt-5 pb-3">{@render header(false)}</div>
      {#if data}<ReportsTab {data} />{/if}
    </HomeCard>
    <div class="h-full w-[clamp(20rem,34vw,24.5rem)] shrink-0"><ReportSettings /></div>
  </div>
{:else if data && view.total > 0 && !list}
  <Overview {data} header={overviewHeader} />
{:else}
  <div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
    <HomeCard label="Usage" class="h-full min-h-0 flex-1 overflow-hidden">
      <div class="flex shrink-0 flex-col gap-3.5 px-6 pt-5 pb-3" data-tauri-drag-region>
        <!-- Next to a panel there is no room for both in one line. -->
        {@render header(!list || rows.length === 0)}
        {#if list && rows.length > 0}
          <div class="flex items-center gap-2.5">
            <label
              class="bg-background border-border focus-within:border-ring flex h-9.5 min-w-0 flex-1 items-center gap-2.5 rounded-full border px-3.5"
            >
              <HugeiconsIcon icon={Search01Icon} class="text-muted-foreground size-4 shrink-0" />
              <input
                bind:value={view.query}
                aria-label="Search"
                placeholder={TABS.find((tab) => tab.id === list)?.search}
                class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
              />
            </label>
            <MonthPicker />
          </div>
        {/if}
      </div>
      <!-- A new list starts at its top. -->
      {#key view.tab}
        <div data-scroll class="min-h-0 flex-1 thin-scroll ps-3 pe-1 pb-3">
          <div class="flex min-h-full flex-col">
            {#if data && view.total > 0 && list}
              <UsageListTab tab={list} {data} all={rows} selected={selected?.id ?? null} />
            {:else if data}
              <Nothing
                icon={ChartColumnIcon}
                title={view.month ? `Nothing was used in ${monthLabel(data.month, data.at)}` : "Nothing to show yet"}
                text={view.month ? undefined : "Use Zeytun for a day and your charts will be here."}
              />
            {:else if view.failed}
              <Nothing
                icon={ChartColumnIcon}
                title="Couldn't read your usage"
                text="Zeytun tries again by itself."
              />
            {/if}
          </div>
        </div>
      {/key}
    </HomeCard>
    {#if data && list && selected}
      <div class="h-full w-[clamp(20rem,34vw,24.5rem)] shrink-0">
        <DetailPanel tab={list} row={selected} {data} />
      </div>
    {/if}
  </div>
{/if}
