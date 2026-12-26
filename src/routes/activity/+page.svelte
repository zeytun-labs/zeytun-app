<script lang="ts">
  import SideColumn from "$lib/components/side-column.svelte";
  import { slidingChips } from "$lib/actions/sliding-highlight";
  import { enter } from "$lib/actions/enter";
  import { onMount, untrack } from "svelte";
  import { afterNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Cancel01Icon, Delete02Icon, PauseIcon, PlayIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import AppPanel from "$lib/components/activity/app-panel.svelte";
  import AppsTab from "$lib/components/activity/apps-tab.svelte";
  import ConnectionPanel from "$lib/components/activity/connection-panel.svelte";
  import ConnectionsTab from "$lib/components/activity/connections-tab.svelte";
  import { activityView as view, type ActivityTab, type AppOrder } from "$lib/components/activity/view.svelte";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import { Button } from "$lib/components/ui/button";
  import * as Tabs from "$lib/components/ui/tabs";
  import { coreGetAppUsage } from "$lib/core/api";
  import { appRows, appTitle, siteOf, type ConnKind } from "$lib/core/connections";
  import type { AppUsage, ConnDto } from "$lib/core/types";
  import { dashboardStore } from "$lib/stores/dashboardStore.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { usageQuery, type UsagePeriod } from "$lib/usage";

  // The backend writes usage to disk every 30 seconds.
  const REFRESH_MS = 30_000;
  /** Rows that follow the speed move this often, not every second. */
  const RANK_MS = 3_000;

  let now = $state(Date.now());

  function showWanted() {
    view.show(page.url.searchParams.get("tab") === "connections" ? "connections" : view.tab);
  }
  afterNavigate(({ from, to }) => {
    // Arriving is handled below; this is a link used while the page is open.
    if (from && from.url.pathname === to?.url.pathname) showWanted();
  });

  onMount(() => {
    showWanted();
    void profileStore.load().catch((error) => console.error("Failed to load profile:", error));
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  // ---- Apps ----

  let usage = $state.raw<AppUsage[]>([]);
  let usageOf = $state<UsagePeriod | null>(null);
  let failed = $state(false);
  let stamp = $state(0);

  $effect(() => {
    if (view.tab !== "apps") return;
    const wanted = view.period;
    let cancelled = false;
    const load = async () => {
      if (document.hidden) return;
      try {
        const next = await coreGetAppUsage(usageQuery(wanted).sinceTs);
        if (cancelled) return;
        usage = next;
        usageOf = wanted;
        failed = false;
        stamp = Date.now();
      } catch (error) {
        if (cancelled) return;
        console.error("Failed to read usage:", error);
        failed = true;
      }
    };
    void load();
    const timer = setInterval(load, REFRESH_MS);
    document.addEventListener("visibilitychange", load);
    return () => {
      cancelled = true;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", load);
    };
  });

  let speeds = $state.raw(new Map<string, number>());
  $effect(() => {
    if (view.tab !== "apps" || view.order !== "speed") return;
    const read = () =>
      (speeds = new Map(dashboardStore.processes.map((app) => [app.name, app.uploadSpeed + app.downloadSpeed])));
    untrack(read);
    const timer = setInterval(read, RANK_MS);
    return () => clearInterval(timer);
  });

  // Nothing is shown before the first answer, so rows don't jump into place.
  const ready = $derived(usageOf !== null || failed);
  const apps = $derived.by(() => {
    if (view.tab !== "apps" || !ready) return [];
    const bySpeed = view.order === "speed";
    return appRows(dashboardStore.processes, usage).sort(
      (a, b) =>
        (bySpeed ? (speeds.get(b.name) ?? 0) - (speeds.get(a.name) ?? 0) : 0) ||
        b.server + b.direct - a.server - a.direct ||
        a.title.localeCompare(b.title),
    );
  });
  const app = $derived(apps.find((item) => item.name === view.app) ?? apps[0]);
  // The open app stays open when another one becomes the first.
  $effect(() => {
    if (app) view.app = app.name;
  });

  const ORDERS: { id: AppOrder; label: string }[] = [
    { id: "used", label: "Most used" },
    { id: "speed", label: "Fastest now" },
  ];

  // ---- Connections ----

  $effect(() => {
    if (view.tab === "connections") return untrack(() => view.follow());
  });

  const KINDS: { id: ConnKind; label: string }[] = [
    { id: "open", label: "Open" },
    { id: "closed", label: "Closed" },
    { id: "blocked", label: "Blocked" },
  ];
  const words = $derived(view.query.trim().toLowerCase());
  const wanted = (conn: ConnDto) =>
    (!view.only || conn.processName === view.only) &&
    (!words ||
      `${conn.host} ${conn.address} ${appTitle(conn.processName)}`.toLowerCase().includes(words));
  const kinds = $derived.by(() => {
    const { open, closed, blocked } = view.kinds;
    if (!view.only && !words) return view.kinds;
    return { open: open.filter(wanted), closed: closed.filter(wanted), blocked: blocked.filter(wanted) };
  });
  const connections = $derived(kinds[view.kind]);

  // The panel keeps its connection after it closes or leaves the list.
  let shown = $state.raw<ConnDto | null>(null);
  $effect(() => {
    if (view.tab !== "connections") return;
    const { open, closed, blocked } = view.kinds;
    const found = [open, closed, blocked].flatMap((list) => list.find((c) => c.id === view.connection) ?? [])[0];
    const first = connections[0];
    untrack(() => {
      if (found) shown = found;
      else if (!shown || shown.id !== view.connection) {
        shown = first ?? null;
        view.connection = first?.id ?? null;
      }
    });
  });

  function showKind(kind: ConnKind) {
    view.kind = kind;
    view.connection = null;
    shown = null;
  }
</script>

{#snippet chip(on: boolean, label: string, count: number | null, onclick: () => void)}
  <button
    type="button"
    aria-pressed={on}
    {onclick}
    class="focus-visible:ring-ring flex h-8 items-center gap-2 rounded-full px-3 text-xs whitespace-nowrap outline-none transition-colors focus-visible:ring-2 {on
      ? ''
      : 'text-muted-foreground hover:text-foreground'}"
    data-item
    data-active={on || undefined}
  >
    {label}
    {#if count !== null}
      <span class="tabular-nums {on ? 'text-muted-foreground' : 'opacity-70'}">{count.toLocaleString("en-US")}</span>
    {/if}
  </button>
{/snippet}

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <HomeCard label="Activity" class="h-full min-h-0 flex-1 overflow-hidden">
    <div class="flex shrink-0 flex-col gap-3.5 px-6 pt-5 pb-3" data-tauri-drag-region>
      <div class="flex items-center justify-between gap-4" data-tauri-drag-region>
        <h1 class="text-xl font-semibold tracking-tight">Activity</h1>
        <Tabs.Root value={view.tab} onValueChange={(value) => view.show(value as ActivityTab)}>
          <Tabs.List class="h-8.5!" aria-label="What to show">
            <Tabs.Trigger value="apps" class="px-3 text-xs">Apps</Tabs.Trigger>
            <Tabs.Trigger value="connections" class="px-3 text-xs">Connections</Tabs.Trigger>
          </Tabs.List>
        </Tabs.Root>
      </div>
      <div class="flex items-center gap-2.5">
        <label
          class="bg-background border-border focus-within:border-ring flex h-9.5 min-w-0 flex-1 items-center gap-2.5 rounded-full border px-3.5"
        >
          <HugeiconsIcon icon={Search01Icon} class="text-muted-foreground size-4 shrink-0" />
          <input
            bind:value={view.query}
            aria-label="Search"
            placeholder={view.tab === "apps" ? "Search apps" : "Search websites, addresses or apps"}
            class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
          />
        </label>
        {#if view.tab === "apps"}
          <Tabs.Root bind:value={view.period}>
            <Tabs.List class="h-8.5!" aria-label="Period">
              <Tabs.Trigger value="today" class="px-3 text-xs">Today</Tabs.Trigger>
              <Tabs.Trigger value="month" class="px-3 text-xs">This month</Tabs.Trigger>
            </Tabs.List>
          </Tabs.Root>
        {:else}
          {#if view.kind !== "open"}
            <Button
              variant="secondary"
              size="icon-lg"
              title="Clear closed and blocked connections"
              aria-label="Clear closed and blocked connections"
              disabled={view.kinds.closed.length + view.kinds.blocked.length === 0}
              onclick={() => void view.clear()}
            >
              <HugeiconsIcon icon={Delete02Icon} />
            </Button>
          {/if}
          <Button
            variant={view.paused ? "default" : "secondary"}
            size="icon-lg"
            title={view.paused ? "Go on" : "Hold the list still"}
            aria-label={view.paused ? "Go on" : "Hold the list still"}
            aria-pressed={view.paused}
            onclick={() => view.togglePause()}
          >
            {#if view.paused}<HugeiconsIcon icon={PlayIcon} />{:else}<HugeiconsIcon icon={PauseIcon} />{/if}
          </Button>
        {/if}
      </div>
      <div class="-mx-1.5 -mb-1 flex flex-wrap items-center" use:slidingChips role="group" aria-label="Show">
        {#if view.tab === "apps"}
          {#each ORDERS as item (item.id)}
            {@render chip(view.order === item.id, item.label, null, () => (view.order = item.id))}
          {/each}
        {:else}
          {#each KINDS as item (item.id)}
            {@render chip(view.kind === item.id, item.label, kinds[item.id].length, () => showKind(item.id))}
          {/each}
          {#if view.only}
            <button
              type="button"
              onclick={() => (view.only = null)}
              title="Show all apps"
              class="bg-primary-tint focus-visible:ring-ring ms-auto flex h-8 min-w-0 items-center gap-2 rounded-full px-3 text-xs outline-none focus-visible:ring-2"
            >
              <span class="max-w-36 truncate">{appTitle(view.only)}</span>
              <HugeiconsIcon icon={Cancel01Icon} class="size-3.5 shrink-0" />
            </button>
          {/if}
        {/if}
      </div>
    </div>

    <div
      class="flex min-h-0 flex-1 flex-col"
      use:enter={{ key: `${view.tab} ${view.kind}`, at: view.tab === "apps" ? 0 : 1 + KINDS.findIndex((item) => item.id === view.kind) }}
    >
    <!-- A new list starts at its top. -->
    {#key `${view.tab} ${view.kind}`}
      <div data-scroll class="min-h-0 flex-1 thin-scroll ps-3 pe-1 pb-3">
        <div class="flex min-h-full flex-col">
          {#if view.tab === "apps"}
            <AppsTab all={apps} {ready} {failed} selected={app?.name ?? null} />
          {:else}
            <ConnectionsTab items={connections} {now} selected={shown?.id ?? null} />
          {/if}
        </div>
      </div>
    {/key}
    </div>
  </HomeCard>

  <SideColumn open={!!(view.tab === "apps" ? app : shown)}>
      {#if view.tab === "apps"}
        {#if app}<AppPanel {app} {stamp} />{/if}
      {:else if shown}
        <ConnectionPanel conn={shown} {now} />
      {/if}
  </SideColumn>
</div>
