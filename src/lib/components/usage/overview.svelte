<script lang="ts">
  import { enter } from "$lib/actions/enter";
  import { compareText, dayBars, monthLabel } from "$lib/core/usage-month";
  import { formatBytes } from "$lib/utils";
  import Rolling from "$lib/components/rolling.svelte";
  import DayBars from "./day-bars.svelte";
  import type { UsageData } from "./view.svelte";

  let { data }: { data: UsageData } = $props();

  const bars = $derived(dayBars(data.detail.hours, data.month, data.at));
  const server = $derived(bars.reduce((sum, bar) => sum + bar.server, 0));
  const direct = $derived(bars.reduce((sum, bar) => sum + bar.direct, 0));
  const total = $derived(formatBytes(server + direct));
  const change = $derived(
    data.comparable ? compareText(server + direct, data.detail.before, data.month, data.at) : null,
  );
</script>

{#snippet amount(color: string, label: string, bytes: number)}
  <span class="flex items-center gap-2">
    <span class="size-2 rounded-full {color}"></span>
    <span class="text-muted-foreground">{label}</span>
    <span class="font-medium tabular-nums">{formatBytes(bytes)}</span>
  </span>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col px-6 pb-4">
  <div use:enter class="mt-1 mb-5 flex shrink-0 flex-wrap items-end justify-between gap-x-5 gap-y-1">
    <div class="flex items-baseline gap-3">
      <span class="text-[clamp(2.5rem,7vh,3.5rem)] leading-none font-semibold tracking-tighter tabular-nums">
        <Rolling value={total.toString()} fromZero />
      </span>
      {#if change}<span class="text-muted-foreground text-[13px]">{change}</span>{/if}
    </div>
    <div class="flex gap-5 text-xs">
      {@render amount("bg-chart-1", "Through a server", server)}
      {@render amount("bg-chart-2", "Direct", direct)}
    </div>
  </div>
  <DayBars {bars} label="{total} in {monthLabel(data.month, data.at)}, by day" />
</div>
