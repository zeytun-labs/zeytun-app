<script lang="ts">
  import { axisTicks, type DayBar } from "$lib/core/usage-month";
  import { cn, formatBytes } from "$lib/utils";

  let { bars, label }: { bars: DayBar[]; label: string } = $props();

  const ticks = $derived(axisTicks(Math.max(0, ...bars.map((bar) => bar.server + bar.direct))));
  const top = $derived(ticks[ticks.length - 1].value);
  const percent = (bytes: number) => `${(bytes / top) * 100}%`;

  let hovered = $state<number | null>(null);
  const shown = $derived(hovered === null ? undefined : bars[hovered]);
</script>

<div class="flex min-h-0 flex-1 text-xs" role="img" aria-label={label}>
  <div class="settle-in text-muted-foreground relative mb-7 w-12 shrink-0 tabular-nums" aria-hidden="true">
    {#each ticks as tick (tick.value)}
      <span class="absolute start-0 translate-y-1/2 leading-none" style:bottom={percent(tick.value)}>
        {tick.label}
      </span>
    {/each}
  </div>
  <div
    class="relative flex min-w-0 flex-1"
    role="presentation"
    onpointerleave={() => (hovered = null)}
  >
    <div class="reveal-x pointer-events-none absolute inset-x-0 top-0 bottom-7" aria-hidden="true">
      {#each ticks as tick, i (tick.value)}
        <span
          class="border-border absolute inset-x-0 border-t {i > 0 ? 'border-dashed' : ''}"
          style:bottom={percent(tick.value)}
        ></span>
      {/each}
    </div>
    {#each bars as bar, i (i)}
      <!-- The whole column reacts, so short bars are easy to point at. -->
      <div
        role="presentation"
        class="relative flex min-w-0 flex-1 flex-col"
        onpointerenter={() => (hovered = bar.future ? null : i)}
      >
        <div
          class="absolute inset-x-[6%] top-0 bottom-7 rounded-lg transition-colors {hovered === i ? 'bg-muted/60' : ''}"
        ></div>
        <div
          class={cn(
            "grow-y relative flex min-h-0 flex-1 flex-col items-center justify-end gap-0.5 transition-opacity",
            hovered !== null && hovered !== i && "opacity-45",
          )}
          style:animation-delay="{i * 14}ms"
        >
          {#if bar.direct > 0}
            <div
              class="direct-bar border-chart-2 min-h-1 w-[64%] max-w-6 rounded-[5px] border transition-[height] duration-500"
              style:height={percent(bar.direct)}
            ></div>
          {/if}
          {#if bar.server > 0}
            <div class="bg-chart-1 min-h-0.75 w-[64%] max-w-6 rounded-[5px] transition-[height] duration-500" style:height={percent(bar.server)}></div>
          {/if}
        </div>
        <span
          class="settle-in flex h-7 shrink-0 items-end justify-center leading-none tabular-nums {hovered === i
            ? ''
            : 'text-muted-foreground'} {bar.future ? 'opacity-50' : ''}"
          style:animation-delay="{i * 14}ms"
        >
          {i + 1}
        </span>
      </div>
    {/each}

    {#if shown && hovered !== null}
      {@const left = hovered < bars.length * 0.65}
      <div
        class="bg-popover border-border pointer-events-none absolute top-1 z-10 w-48 rounded-[18px] border px-3.5 py-3 shadow-lg"
        style:inset-inline-start={left ? `calc(${((hovered + 1) / bars.length) * 100}% + 6px)` : null}
        style:inset-inline-end={left ? null : `calc(${(1 - hovered / bars.length) * 100}% + 6px)`}
      >
        <p class="mb-1.5 text-[13px] font-medium">
          {shown.date.toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" })}
        </p>
        {#each [["bg-chart-1", "Through a server", shown.server], ["bg-chart-2", "Direct", shown.direct]] as const as [color, name, bytes] (name)}
          <p class="flex h-5.5 items-center gap-2">
            <span class="size-2 rounded-full {color}"></span>
            <span class="text-muted-foreground flex-1">{name}</span>
            <span class="font-medium tabular-nums">{formatBytes(bytes)}</span>
          </p>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .direct-bar {
    background: repeating-linear-gradient(-45deg, var(--chart-2) 0 1.5px, transparent 1.5px 4px);
  }
</style>
