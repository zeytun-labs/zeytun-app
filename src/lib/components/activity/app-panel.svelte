<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Add01Icon,
    ArrowDown02Icon,
    ArrowUp02Icon,
    Cancel01Icon,
    EthernetPortIcon,
  } from "@hugeicons/core-free-icons";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Rolling from "$lib/components/rolling.svelte";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { coreGetAppSites } from "$lib/core/api";
  import { topSites, type AppRow } from "$lib/core/connections";
  import { countOf } from "$lib/core/server-view";
  import { usageQuery } from "$lib/usage";
  import { formatBytes, formatSpeed } from "$lib/utils";
  import SiteIcon from "./site-icon.svelte";
  import { activityView as view, ruleForApp } from "./view.svelte";

  let {
    app,
    /** Changes when the numbers were read again. */
    stamp,
  }: { app: AppRow; stamp: number } = $props();

  const name = $derived(app.name);
  const total = $derived(app.server + app.direct);
  const match = $derived(ruleForApp(app.name, app.path));

  let sites = $state.raw<{ site: string; bytes: number }[] | null>(null);
  let sitesFor = "";
  $effect(() => {
    void stamp;
    const wanted = `${view.period} ${name}`;
    if (sitesFor !== wanted) sites = null;
    let cancelled = false;
    coreGetAppSites(name, usageQuery(view.period).sinceTs).then(
      (entries) => {
        if (cancelled) return;
        sites = topSites(entries, 6).filter((entry) => entry.bytes > 0);
        sitesFor = wanted;
      },
      (error) => console.error("Failed to read websites:", error),
    );
    return () => (cancelled = true);
  });
</script>

{#snippet speed(icon: typeof ArrowDown02Icon, color: string, label: string, value: number)}
  <div class="min-w-0 flex-1">
    <div class="text-muted-foreground flex items-center gap-1.5 text-[13px]">
      <HugeiconsIcon {icon} class="size-4 {color}" />
      {label}
    </div>
    <div class="mt-0.5 truncate text-xl leading-7 font-semibold tracking-tight tabular-nums">
      <Rolling value={formatSpeed(value)} />
    </div>
  </div>
{/snippet}

{#snippet amount(color: string, label: string, bytes: number)}
  <span class="flex items-center gap-1.5">
    <span class="size-2 rounded-full {color}"></span>
    <span class="text-muted-foreground">{label}</span>
    <span class="font-medium tabular-nums">{formatBytes(bytes)}</span>
  </span>
{/snippet}

<Panel swap={app.name} title={app.title} subtitle={app.open.length > 0 ? countOf(app.open.length, "connection") : "No connections"}>
  {#snippet icon()}<ProcessIcon name={app.name} path={app.path} class="size-10 shrink-0" />{/snippet}

  <div class="flex gap-4">
    {@render speed(ArrowDown02Icon, "text-chart-1", "Download", app.down)}
    {@render speed(ArrowUp02Icon, "text-chart-2", "Upload", app.up)}
  </div>

  <div>
    <h3 class="mb-2.5 text-[13px] font-medium">{view.period === "today" ? "Today" : "This month"}</h3>
    <div class="flex h-2.5 gap-0.75" aria-hidden="true">
      {#if total === 0}
        <div class="bg-muted w-full rounded-full"></div>
      {:else}
        {#if app.server > 0}
          <div
            class="bg-chart-1 min-w-2.5 rounded-full transition-[width] duration-500"
            style:width="{(app.server / total) * 100}%"
          ></div>
        {/if}
        {#if app.direct > 0}<div class="bg-chart-2 min-w-2.5 flex-1 rounded-full"></div>{/if}
      {/if}
    </div>
    <div class="mt-3 flex flex-wrap gap-x-5 gap-y-1 text-[13px]">
      {@render amount("bg-chart-1", "Through server", app.server)}
      {@render amount("bg-chart-2", "Direct", app.direct)}
    </div>
  </div>

  {#if sites && sites.length > 0}
    <div>
      <h3 class="mb-1.5 text-[13px] font-medium">Top websites</h3>
      <ul>
        {#each sites as { site, bytes } (site)}
          <li class="flex h-8.5 items-center gap-3 text-[13px]">
            <SiteIcon {site} />
            <span class="min-w-0 flex-1 truncate" title={site}>{site}</span>
            <span class="text-muted-foreground shrink-0 tabular-nums">{formatBytes(bytes)}</span>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#snippet footer()}
    <Button variant="secondary" size="lg" onclick={() => view.showConnections(app.name)}>
      <HugeiconsIcon icon={EthernetPortIcon} />
      Show its connections
    </Button>
    {#if match}
      <Button variant="secondary" size="lg" class="min-w-0" onclick={() => view.newRule(match)}>
        <HugeiconsIcon icon={Add01Icon} />
        <span class="truncate">New rule for {app.title}</span>
      </Button>
    {:else}
      <p class="text-muted-foreground text-center text-xs leading-4.5">
        {app.name === "System"
          ? "Zeytun can't tell which app this was, so it can't have a rule."
          : "Open the app to make a rule for it."}
      </p>
    {/if}
    {#if app.open.length > 0}
      <Button
        variant="ghost"
        size="lg"
        class="text-destructive hover:text-destructive hover:bg-destructive-tint [&_svg]:text-destructive self-start px-3"
        onclick={() => void view.close(app.open)}
      >
        <HugeiconsIcon icon={Cancel01Icon} />
        Close its connections
      </Button>
    {/if}
  {/snippet}
</Panel>
