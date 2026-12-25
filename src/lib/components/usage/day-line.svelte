<script lang="ts">
  import type { DayBar } from "$lib/core/usage-month";
  import LineChart from "./line-chart.svelte";

  /** Only days that have started. */
  let { bars, direct = false }: { bars: DayBar[]; direct?: boolean } = $props();

  const dateText = (i: number) => bars[i].date.toLocaleDateString("en-US", { month: "short", day: "numeric" });
  const axis = $derived.by(() => {
    const last = bars.length - 1;
    const spots = last < 3 ? [0, last] : [0, last / 3, (last * 2) / 3, last];
    return [...new Set(spots.map(Math.round))].map((at) => ({
      at,
      text: at === 0 || at === last ? dateText(at) : `${bars[at].date.getDate()}`,
    }));
  });
</script>

<LineChart title="Each day" values={bars.map((bar) => bar.server + bar.direct)} label={dateText} {axis} {direct} />
