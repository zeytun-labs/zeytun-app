<script lang="ts">
  import HomeCard from "$lib/components/home/home-card.svelte";
  import { busiestText, compareText, dayBars, monthLabel, weekHours } from "$lib/core/usage-month";
  import { formatBytes } from "$lib/utils";
  import type { Snippet } from "svelte";
  import DayBars from "./day-bars.svelte";
  import FlowChart from "./flow-chart.svelte";
  import HeatMap from "./heat-map.svelte";
  import { usageView as view, type UsageData } from "./view.svelte";

  let { data, header }: { data: UsageData; header: Snippet } = $props();

  const bars = $derived(dayBars(data.detail.hours, data.month, data.at));
  const server = $derived(bars.reduce((sum, bar) => sum + bar.server, 0));
  const direct = $derived(bars.reduce((sum, bar) => sum + bar.direct, 0));
  const total = $derived(formatBytes(server + direct));
  const change = $derived(
    data.comparable ? compareText(server + direct, data.detail.before, data.month, data.at) : null,
  );
  const grid = $derived(weekHours(data.detail.hours, data.month, data.at));
</script>

{#snippet amount(color: string, label: string, bytes: number)}
  <span class="flex items-center gap-2">
    <span class="size-2 rounded-full {color}"></span>
    <span class="text-muted-foreground">{label}</span>
    <span class="font-medium tabular-nums">{formatBytes(bytes)}</span>
  </span>
{/snippet}

<div class="flex h-full min-h-0 flex-col gap-3" data-tauri-drag-region>
  <HomeCard label="Usage" class="min-h-0 flex-[1.08] overflow-hidden px-6 pt-5 pb-4">
    {@render header()}
    <div class="mt-4 mb-5 flex shrink-0 flex-wrap items-end justify-between gap-x-5 gap-y-1">
      <div class="flex items-baseline gap-3">
        <span class="text-[clamp(2.5rem,7vh,3.5rem)] leading-none font-semibold tracking-tighter tabular-nums">
          {total}
        </span>
        {#if change}<span class="text-muted-foreground text-[13px]">{change}</span>{/if}
      </div>
      <div class="flex gap-5 text-xs">
        {@render amount("bg-chart-1", "Through a server", server)}
        {@render amount("bg-chart-2", "Direct", direct)}
      </div>
    </div>
    <DayBars {bars} label="{total} in {monthLabel(data.month, data.at)}, by day" />
  </HomeCard>

  <div class="flex min-h-0 flex-1 gap-3">
    <HomeCard label="Where it goes" class="min-h-0 flex-[1.18] overflow-hidden px-6 pt-5 pb-5">
      <div class="mb-4 flex shrink-0 items-baseline justify-between gap-4">
        <h2 class="text-[15px] font-medium whitespace-nowrap">Where it goes</h2>
        <p class="text-muted-foreground truncate text-xs">Apps on the left, groups on the right</p>
      </div>
      <FlowChart detail={data.detail} ways={view.ways} />
    </HomeCard>
    <HomeCard label="When you use it most" class="min-h-0 flex-1 overflow-hidden px-6 pt-5 pb-5">
      <h2 class="shrink-0 text-[15px] font-medium">When you use it most</h2>
      <p class="text-muted-foreground mt-0.5 mb-3.5 shrink-0 text-[13px]">{busiestText(grid)}</p>
      <HeatMap {grid} />
    </HomeCard>
  </div>
</div>
