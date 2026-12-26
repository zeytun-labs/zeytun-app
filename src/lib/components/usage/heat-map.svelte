<script lang="ts">
  import { heatLevel, WEEKDAYS } from "$lib/core/usage-month";
  import { formatBytes } from "$lib/utils";

  let { grid }: { grid: number[][] } = $props();

  const peak = $derived(Math.max(0, ...grid.flat()));
  const LEVELS = [
    "var(--muted)",
    ...[28, 50, 74, 100].map((part) => `color-mix(in oklab, var(--chart-1) ${part}%, var(--muted))`),
  ];
  const clock = (hour: number) => `${String(hour).padStart(2, "0")}:00`;
</script>

<div class="flex min-h-0 flex-1 flex-col text-xs">
  <div
    class="grid min-h-0 flex-1 grid-cols-[2.25rem_repeat(24,minmax(0,1fr))] grid-rows-[repeat(7,minmax(0,1fr))] gap-[clamp(2px,0.35vw,4px)]"
    role="img"
    aria-label="Usage for each hour of the week"
  >
    {#each grid as row, day (day)}
      <span class="text-muted-foreground flex items-center leading-none">{WEEKDAYS[day]}</span>
      {#each row as bytes, hour (hour)}
        <span
          class="pop-in rounded-[4px]"
          style:animation-delay="{(hour + day) * 14}ms"
          style:background={LEVELS[heatLevel(bytes, peak)]}
          title="{WEEKDAYS[day]} {clock(hour)}: {bytes > 0 ? `usually ${formatBytes(bytes)}` : 'nothing'}"
        ></span>
      {/each}
    {/each}
  </div>
  <div class="text-muted-foreground mt-2.5 flex shrink-0 justify-between ps-10 tabular-nums" aria-hidden="true">
    {#each [0, 6, 12, 18, 23] as hour (hour)}<span>{clock(hour)}</span>{/each}
  </div>
  <div class="text-muted-foreground mt-3 flex shrink-0 items-center justify-end gap-1.5" aria-hidden="true">
    <span class="me-1">Less</span>
    {#each LEVELS as color (color)}<span class="size-3 rounded-[4px]" style:background={color}></span>{/each}
    <span class="ms-1">More</span>
  </div>
</div>
