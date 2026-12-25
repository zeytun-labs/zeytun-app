<script lang="ts">
  import { area, curveMonotoneX, line } from "d3-shape";
  import type { SpeedSample } from "$lib/core/tools";

  let {
    samples,
    seconds,
    live,
  }: {
    samples: SpeedSample[];
    /** How long the test may take. */
    seconds: number;
    live: boolean;
  } = $props();

  let width = $state(0);
  let height = $state(0);
  const last = $derived(samples.at(-1));
  // A test that ended early still fills the width.
  const span = $derived(live ? seconds * 1000 : (last?.at ?? 1));
  const peak = $derived(Math.max(1e6, ...samples.map((s) => Math.max(s.down, s.up))) * 1.12);
  const x = (sample: SpeedSample) => Math.min(1, sample.at / span) * width;
  const y = (bits: number) => height - 1 - (bits / peak) * (height - 8);

  const draw = (of: (s: SpeedSample) => number) =>
    line<SpeedSample>().x(x).y((s) => y(of(s))).curve(curveMonotoneX)(samples) ?? "";
  const down = $derived(draw((s) => s.down));
  const up = $derived(draw((s) => s.up));
  const fill = $derived(
    area<SpeedSample>().x(x).y0(height).y1((s) => y(s.down)).curve(curveMonotoneX)(samples) ?? "",
  );
</script>

<div class="h-31 shrink-0" bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true">
  {#if width > 0 && height > 0}
    <svg {width} {height} class="block overflow-visible">
      <defs>
        <pattern id="quality-dots" width="7" height="7" patternUnits="userSpaceOnUse">
          <circle cx="2" cy="2" r="1" fill="var(--chart-1)" />
        </pattern>
        <linearGradient id="quality-fade" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color="#fff" stop-opacity="0.75" />
          <stop offset="1" stop-color="#fff" stop-opacity="0.15" />
        </linearGradient>
        <mask id="quality-mask"><rect {width} {height} fill="url(#quality-fade)" /></mask>
      </defs>
      {#each [0, 1 / 3, 2 / 3] as part (part)}
        <line x1="0" x2={width} y1={part * height + 1} y2={part * height + 1} stroke="var(--border)" stroke-dasharray="3 4" />
      {/each}
      <line x1="0" x2={width} y1={height - 0.5} y2={height - 0.5} stroke="var(--border)" />
      <path d={fill} fill="url(#quality-dots)" mask="url(#quality-mask)" />
      <path d={up} fill="none" stroke="var(--chart-2)" stroke-width="2" />
      <path d={down} fill="none" stroke="var(--chart-1)" stroke-width="2" />
      {#if live && last}
        {#each [{ bits: last.up, color: "var(--chart-2)" }, { bits: last.down, color: "var(--chart-1)" }] as end (end.color)}
          <circle cx={x(last)} cy={y(end.bits)} r="8" fill={end.color} opacity="0.3" />
          <circle cx={x(last)} cy={y(end.bits)} r="4" fill={end.color} />
        {/each}
      {/if}
    </svg>
  {/if}
</div>
