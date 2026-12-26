<script lang="ts">
  import type { Sprite } from "./sprites";

  let {
    sprite,
    scale = 1,
    class: className = "",
    style = "",
  }: { sprite: Sprite; scale?: number; class?: string; style?: string } = $props();
</script>

<svg
  width={sprite.w * scale}
  height={sprite.h * scale}
  viewBox="0 0 {sprite.w} {sprite.h}"
  shape-rendering="crispEdges"
  class="block {className}"
  {style}
  aria-hidden="true"
>
  {#each sprite.paths as path (path.fill)}
    <path d={path.d} fill={path.fill} />
  {/each}
</svg>
