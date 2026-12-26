<script lang="ts">
  // The second row of the overview. Its cards are there before the numbers
  // are, so nothing changes size when they arrive.
  import { enter } from "$lib/actions/enter";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import { busiestText, weekHours } from "$lib/core/usage-month";
  import FlowChart from "./flow-chart.svelte";
  import HeatMap from "./heat-map.svelte";
  import { usageView as view, type UsageData } from "./view.svelte";

  let { data }: { data: UsageData | null } = $props();

  const grid = $derived(data ? weekHours(data.detail.hours, data.month, data.at) : null);
</script>

<div class="flex min-h-0 flex-1 gap-3" use:enter={{ y: 16, delay: 60 }}>
  <HomeCard label="Where it goes" class="min-h-0 flex-[1.18] overflow-hidden px-6 pt-5 pb-5">
    <div class="mb-4 flex shrink-0 items-baseline justify-between gap-4">
      <h2 class="text-[15px] font-medium whitespace-nowrap">Where it goes</h2>
      <p class="text-muted-foreground truncate text-xs">Apps on the left, groups on the right</p>
    </div>
    {#if data}
      <div class="flex min-h-0 flex-1 flex-col" use:enter>
        <FlowChart detail={data.detail} ways={view.ways} />
      </div>
    {/if}
  </HomeCard>
  <HomeCard label="When you use it most" class="min-h-0 flex-1 overflow-hidden px-6 pt-5 pb-5">
    <h2 class="shrink-0 text-[15px] font-medium">When you use it most</h2>
    {#if grid}
      <div class="flex min-h-0 flex-1 flex-col" use:enter={{ delay: 60 }}>
        <p class="text-muted-foreground mt-0.5 mb-3.5 shrink-0 text-[13px]">{busiestText(grid)}</p>
        <HeatMap {grid} />
      </div>
    {/if}
  </HomeCard>
</div>
