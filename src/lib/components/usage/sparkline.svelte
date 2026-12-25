<script lang="ts">
  import { curveMonotoneX, line } from "d3-shape";

  let { values }: { values: number[] } = $props();

  const WIDTH = 66;
  const HEIGHT = 22;
  const path = $derived.by(() => {
    const top = Math.max(1, ...values);
    return line<number>()
      .x((_, i) => 1 + (i / (values.length - 1)) * (WIDTH - 2))
      .y((value) => HEIGHT - 1.5 - (value / top) * (HEIGHT - 3))
      .curve(curveMonotoneX)(values);
  });
</script>

<svg width={WIDTH} height={HEIGHT} aria-hidden="true" class="text-muted-foreground shrink-0">
  <!-- One day is a point, not a line. -->
  {#if values.length > 1}
    <path d={path} fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
  {/if}
</svg>
