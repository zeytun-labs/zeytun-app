<script lang="ts">
  /** Green and orange, as wide as this row is next to the biggest one. */
  let { server, direct, top }: { server: number; direct: number; top: number } = $props();
</script>

<span class="flex h-1 gap-0.5 transition-[width] duration-500 motion-reduce:transition-none" style:width="{Math.max(2, ((server + direct) / Math.max(1, top)) * 100)}%" aria-hidden="true">
  {#if server > 0}<span class="bg-chart-1 min-w-1 rounded-full" style:flex-grow={server} style:flex-basis="0"></span>{/if}
  {#if direct > 0}<span class="bg-chart-2 min-w-1 rounded-full" style:flex-grow={direct} style:flex-basis="0"></span>{/if}
</span>
