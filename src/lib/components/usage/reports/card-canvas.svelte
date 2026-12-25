<script lang="ts">
  import type { Card } from "$lib/core/reports";
  import { themePreference } from "$lib/theme.svelte";
  import { drawCard, readLook, SHAPES, type Icons, type Shape } from "./draw-card";

  let {
    card,
    shape = "story",
    icons,
    progress,
    width,
  }: {
    card: Card;
    shape?: Shape;
    icons: Icons;
    progress?: { index: number; count: number };
    /** In pixels on the page; the height follows the shape. */
    width: number;
  } = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  const size = $derived(SHAPES[shape]);
  const height = $derived((width / size.width) * size.height);

  // "System" can change without the setting changing.
  let theme = $state(0);
  $effect(() => {
    const observer = new MutationObserver(() => theme++);
    observer.observe(document.documentElement, { attributeFilter: ["class"] });
    return () => observer.disconnect();
  });

  $effect(() => {
    void theme;
    void themePreference.value;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx || width <= 0) return;
    const scale = (width / size.width) * Math.min(3, window.devicePixelRatio || 1);
    canvas.width = Math.round(size.width * scale);
    canvas.height = Math.round(size.height * scale);
    ctx.scale(scale, scale);
    drawCard(ctx, card, size, { look: readLook(), icons, progress });
  });

  // What the picture says, for screen readers.
  const words = $derived(
    [
      card.kicker,
      card.title,
      card.note,
      ...(card.visual?.kind === "facts" ? card.visual.rows.map((row) => `${row.label}: ${row.value}`) : []),
      ...(card.rows ?? []).map((row) => `${row.label}: ${row.value}`),
      card.caption,
    ]
      .filter(Boolean)
      .join(". "),
  );
</script>

<div
  role="img"
  aria-label={words}
  class="overflow-hidden {card.tone === 'plain' ? 'ring-border ring-1' : ''}"
  style:width="{width}px"
  style:height="{height}px"
  style:border-radius="{Math.min(width, height) * 0.075}px"
>
  <canvas bind:this={canvas} class="block size-full"></canvas>
</div>
