<script lang="ts">
  import { shareRoom } from "$lib/core/usage-month";
  import { formatBytes } from "$lib/utils";

  let { parts }: { parts: { name: string; bytes: number; direct: boolean }[] } = $props();

  const SIZE = 92;
  const WIDTH = 12;
  const RADIUS = (SIZE - WIDTH) / 2;
  const AROUND = 2 * Math.PI * RADIUS;
  /** Round ends reach half a stroke past the line; this keeps them apart. */
  const GAP = WIDTH + 3;

  const looks = $derived.by(() => {
    let green = 0;
    let orange = 0;
    return parts.map((part) => {
      const step = part.direct ? orange++ : green++;
      const color = part.direct ? "var(--chart-2)" : "var(--chart-1)";
      // Several groups are all "through a server", so they share its color.
      return { ...part, color: step === 0 ? color : `color-mix(in oklab, ${color} ${Math.max(30, 100 - step * 30)}%, var(--muted))` };
    });
  });
  const arcs = $derived.by(() => {
    if (looks.length < 2) return [];
    let start = 0;
    return shareRoom(looks.map((part) => part.bytes), AROUND, GAP + 0.5).map((length, i) => {
      const arc = { color: looks[i].color, length: length - GAP, start: start + GAP / 2 };
      start += length;
      return arc;
    });
  });
</script>

<div class="flex items-center gap-5">
  <svg width={SIZE} height={SIZE} viewBox="0 0 {SIZE} {SIZE}" class="shrink-0 -rotate-90" aria-hidden="true">
    {#if looks.length === 1}
      <circle cx={SIZE / 2} cy={SIZE / 2} r={RADIUS} fill="none" stroke={looks[0].color} stroke-width={WIDTH} />
    {/if}
    {#each arcs as arc, i (i)}
      <circle
        cx={SIZE / 2}
        cy={SIZE / 2}
        r={RADIUS}
        fill="none"
        stroke={arc.color}
        stroke-width={WIDTH}
        stroke-linecap="round"
        stroke-dasharray="{arc.length} {AROUND}"
        stroke-dashoffset={-arc.start}
        class="arc"
        style:animation-delay="{i * 90}ms"
      />
    {/each}
  </svg>
  <ul class="min-w-0 flex-1 text-[13px]">
    {#each looks as part, i (i)}
      <li class="flex h-7 items-center gap-2">
        <span class="size-2 shrink-0 rounded-full" style:background={part.color}></span>
        <span class="text-muted-foreground min-w-0 flex-1 truncate" title={part.name}>{part.name}</span>
        <span class="shrink-0 font-medium tabular-nums">{formatBytes(part.bytes)}</span>
      </li>
    {/each}
  </ul>
</div>

<style>
  .arc {
    animation: draw 700ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
  }
  @keyframes draw {
    from {
      stroke-dasharray: 0 999;
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .arc {
      animation: none;
    }
  }
</style>
