<script lang="ts">
  import { area, curveMonotoneX, line } from "d3-shape";
  import { formatBytes } from "$lib/utils";

  let {
    title,
    values,
    label,
    axis,
    rest = values.length - 1,
    mark = false,
    direct = false,
    height = 112,
  }: {
    title: string;
    values: number[];
    /** What a point is called, like "Dec 9" or "03:20". */
    label: (i: number) => string;
    /** Points named under the chart, and how. */
    axis: { at: number; text: string }[];
    /** Where the dot is while nobody points at the chart. */
    rest?: number;
    /** A line down from the dot. */
    mark?: boolean;
    direct?: boolean;
    height?: number;
  } = $props();

  const PAD = 6;
  const id = $props.id();
  let width = $state(0);

  const top = $derived(Math.max(1, ...values));
  const x = (i: number) => (values.length < 2 ? width / 2 : PAD + (i / (values.length - 1)) * (width - PAD * 2));
  const y = (value: number) => height - 1 - (value / top) * (height - PAD - 1);
  const stroke = $derived(line<number>().x((_, i) => x(i)).y(y).curve(curveMonotoneX)(values));
  const fill = $derived(area<number>().x((_, i) => x(i)).y0(height).y1(y).curve(curveMonotoneX)(values));

  let hovered = $state<number | null>(null);
  const at = $derived(Math.max(0, Math.min(hovered ?? rest, values.length - 1)));

  function point(event: PointerEvent & { currentTarget: SVGSVGElement }) {
    const from = event.currentTarget.getBoundingClientRect().left;
    const step = (width - PAD * 2) / Math.max(1, values.length - 1);
    const i = Math.round((event.clientX - from - PAD) / step);
    hovered = Math.max(0, Math.min(values.length - 1, i));
  }
</script>

<div class={direct ? "text-chart-2" : "text-chart-1"}>
  <div class="mb-2.5 flex items-baseline justify-between text-[13px]">
    <h3 class="text-foreground font-medium">{title}</h3>
    <span class="text-muted-foreground text-xs tabular-nums {hovered === null ? 'invisible' : ''}">
      {label(at)}: {formatBytes(values[at] ?? 0)}
    </span>
  </div>
  <div bind:clientWidth={width}>
    <svg
      {width}
      {height}
      class="block"
      role="img"
      aria-label={title}
      onpointermove={point}
      onpointerleave={() => (hovered = null)}
    >
      <defs>
        <pattern id="{id}-dots" width="6" height="6" patternUnits="userSpaceOnUse">
          <circle cx="3" cy="3" r="0.9" fill="currentColor" />
        </pattern>
      </defs>
      {#each [0.5, height / 3, (height * 2) / 3] as line (line)}
        <line x2={width} y1={line} y2={line} class="stroke-border" stroke-dasharray="3 4" />
      {/each}
      <line x2={width} y1={height - 0.5} y2={height - 0.5} class="stroke-border" />
      <g class="reveal-x">
        <path d={fill} fill="url(#{id}-dots)" opacity="0.55" />
        <path d={stroke} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
      </g>
      {#if hovered !== null || mark}
        <line x1={x(at)} x2={x(at)} y2={height} class="stroke-chart-3" stroke-dasharray={hovered === null ? "3 4" : null} />
      {/if}
      <circle cx={x(at)} cy={y(values[at] ?? 0)} r="6" fill="currentColor" opacity="0.25" />
      <circle cx={x(at)} cy={y(values[at] ?? 0)} r="3.5" fill="currentColor" />
    </svg>
  </div>
  <div class="text-muted-foreground relative mt-2 h-4 text-xs tabular-nums" aria-hidden="true">
    {#each axis as { at, text }, i (at)}
      <span
        class="absolute whitespace-nowrap {i === 0 ? '' : i === axis.length - 1 ? '-translate-x-full' : '-translate-x-1/2'}"
        style:left={i === 0 ? 0 : i === axis.length - 1 ? "100%" : `${(at / Math.max(1, values.length - 1)) * 100}%`}
      >
        {text}
      </span>
    {/each}
  </div>
</div>
