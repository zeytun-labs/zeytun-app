<script lang="ts">
  import type { Snippet } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { cubicInOut } from "svelte/easing";

  /**
   * The detail column beside a page's main card. It slides open and closed
   * instead of popping in, so the main card resizes smoothly with it.
   *
   * The parent row keeps its `gap-3`; the column cancels it with `-ms-3` and
   * puts the same space back inside (`ps-3`). That way the gap belongs to the
   * column and shrinks with it, instead of snapping away after the animation.
   */
  let { open, children }: { open: boolean; children: Snippet } = $props();

  function reveal(node: HTMLElement) {
    const width = node.offsetWidth;
    return {
      // In-out, not out: both cards move together, and a fast start reads
      // as a snap when the whole layout resizes.
      duration: prefersReducedMotion.current ? 0 : 340,
      easing: cubicInOut,
      css: (t: number) => `width: ${t * width}px; opacity: ${Math.min(1, t * 1.6)}`,
    };
  }
</script>

{#if open}
  <div class="-ms-3 h-full shrink-0 overflow-hidden" transition:reveal>
    <!-- Fixed width inside, so the panel never reflows while the column moves. -->
    <div class="h-full w-[calc(clamp(20rem,34vw,24.5rem)+0.75rem)] ps-3">
      {@render children()}
    </div>
  </div>
{/if}
