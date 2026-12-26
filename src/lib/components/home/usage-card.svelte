<script lang="ts">
  import * as Tabs from "$lib/components/ui/tabs";
  import { coreGetUsage } from "$lib/core/api";
  import type { UsageReport } from "$lib/core/types";
  import { powerStore } from "$lib/stores/power.svelte";
  import { buildUsage, usageQuery, type UsagePeriod } from "$lib/usage";
  import { cn, formatBytes } from "$lib/utils";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Rolling from "$lib/components/rolling.svelte";
  import HomeCard from "./home-card.svelte";

  // The backend writes usage to disk every 30 seconds.
  const REFRESH_MS = 30_000;

  let period = $state<UsagePeriod>("today");
  let report = $state.raw<UsageReport | null>(null);
  let loadedFor = $state<UsagePeriod | null>(null);
  let failed = $state(false);

  $effect(() => {
    const wanted = period;
    let cancelled = false;
    const load = async () => {
      if (document.hidden) return;
      const { sinceTs, bucketSecs } = usageQuery(wanted);
      try {
        const next = await coreGetUsage(sinceTs, bucketSecs);
        if (cancelled) return;
        report = next;
        loadedFor = wanted;
        failed = false;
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

  const usage = $derived(buildUsage(loadedFor === period ? report : null, period));
  const total = $derived(formatBytes(usage.total));
  const share = $derived(usage.total > 0 ? (usage.server / usage.total) * 100 : 0);
  const peak = $derived(Math.max(1, ...usage.bars.map((b) => b.server + b.direct)));
  const showBars = $derived(powerStore.phase === "off" || powerStore.phase === "stopping");
  const apps = $derived(
    loadedFor === period ? (report?.top_processes ?? []).slice(0, showBars ? 5 : 4) : [],
  );

  let hovered = $state<number | null>(null);
  const shown = $derived(hovered === null ? null : usage.bars[hovered]);
  const axis = $derived(
    period === "today"
      ? ["00:00", "06:00", "12:00", "18:00", "24:00"]
      : [0, 0.25, 0.5, 0.75, 1].map(
          (at) => usage.bars[Math.round(at * (usage.bars.length - 1))].label,
        ),
  );
</script>

{#snippet amount(color: string, label: string, bytes: number)}
  <div class="flex items-center gap-1.5">
    <span class="size-2 rounded-full {color}"></span>
    <span class="text-muted-foreground">{label}</span>
    <span class="font-medium tabular-nums">{formatBytes(bytes).toString()}</span>
  </div>
{/snippet}

<HomeCard label="Usage" class="min-h-0 flex-1 overflow-hidden p-5">
  <div class="flex shrink-0 items-center justify-between">
    <div class="flex items-baseline gap-2">
      <span class="text-[28px] leading-8 font-semibold tracking-tight tabular-nums">
        <Rolling value={total.toString()} />
      </span>
      <span class="text-muted-foreground text-[13px]">
        {shown ? shown.label : period === "today" ? "today" : "this month"}
      </span>
    </div>
    <Tabs.Root bind:value={period}>
      <Tabs.List class="h-8!" aria-label="Period">
        <Tabs.Trigger value="today" class="px-3 text-xs">Today</Tabs.Trigger>
        <Tabs.Trigger value="month" class="px-3 text-xs">This month</Tabs.Trigger>
      </Tabs.List>
    </Tabs.Root>
  </div>

  <div class="mt-4 flex h-2.5 shrink-0 gap-0.75" aria-hidden="true">
    {#if usage.total === 0}
      <div class="bg-muted w-full rounded-full"></div>
    {:else}
      {#if usage.server > 0}
        <div
          class="bg-chart-1 min-w-2.5 rounded-full transition-[width] duration-500"
          style="width: {share}%"
        ></div>
      {/if}
      {#if usage.direct > 0}
        <div class="bg-chart-2 min-w-2.5 flex-1 rounded-full"></div>
      {/if}
    {/if}
  </div>

  <div class="mt-3.5 flex shrink-0 gap-5 text-[13px]">
    {@render amount("bg-chart-1", "Through server", shown?.server ?? usage.server)}
    {@render amount("bg-chart-2", "Direct", shown?.direct ?? usage.direct)}
  </div>

  {#if showBars}
    <div class="mt-4 flex min-h-24 flex-1 flex-col">
      <div
        class="relative flex min-h-0 flex-1 items-stretch"
        role="img"
        aria-label={`Usage per ${period === "today" ? "hour" : "day"}`}
        onpointerleave={() => (hovered = null)}
      >
        <div
          class="pointer-events-none absolute inset-0 flex flex-col justify-between"
          aria-hidden="true"
        >
          <span class="border-border border-t border-dashed"></span>
          <span class="border-border border-t border-dashed"></span>
          <span class="border-border border-t border-dashed"></span>
          <span class="border-border border-t"></span>
        </div>
        {#each usage.bars as bar, i (i)}
          <!-- The whole column reacts, so short bars are easy to point at. -->
          <div
            role="presentation"
            class={cn(
              "grow-y relative flex flex-1 flex-col items-center justify-end gap-0.5 transition-opacity",
              hovered !== null && hovered !== i && "opacity-40",
            )}
            style:animation-delay="{i * 16}ms"
            onpointerenter={() => (hovered = bar.future ? null : i)}
          >
            {#if bar.direct > 0}
              <div
                class="direct-bar border-chart-2 min-h-1 w-[68%] max-w-5 rounded-[5px] border transition-[height] duration-500"
                style="height: {(bar.direct / peak) * 96}%"
              ></div>
            {/if}
            {#if bar.server > 0}
              <div
                class="bg-chart-1 min-h-0.75 w-[68%] max-w-5 rounded-[5px] transition-[height] duration-500"
                style="height: {(bar.server / peak) * 96}%"
              ></div>
            {/if}
          </div>
        {/each}
      </div>
      <div class="text-muted-foreground mt-2.5 flex shrink-0 justify-between text-xs tabular-nums">
        {#each axis as label, i (i)}<span>{label}</span>{/each}
      </div>
    </div>
  {/if}

  <ul class="mt-3 flex min-h-0 flex-col {showBars ? 'shrink-0' : 'flex-1 overflow-y-auto'}">
    {#each apps as app (app.name)}
      <li class="flex h-9.5 shrink-0 items-center gap-3 text-[13px]">
        <ProcessIcon name={app.name} class="size-5.5 shrink-0" />
        <span class="min-w-0 flex-1 truncate font-medium">{app.name || "Unknown app"}</span>
        <span class="text-muted-foreground tabular-nums">
          {formatBytes(app.up + app.down).toString()}
        </span>
      </li>
    {:else}
      <li class="text-muted-foreground py-4 text-center text-[13px]">
        {#if failed}
          Couldn't read your usage
        {:else if loadedFor === period}
          Nothing used {period === "today" ? "today" : "this month"} yet
        {/if}
      </li>
    {/each}
  </ul>
</HomeCard>

<style>
  .direct-bar {
    background: repeating-linear-gradient(
      -45deg,
      var(--chart-2) 0 1.5px,
      transparent 1.5px 4px
    );
  }
</style>
