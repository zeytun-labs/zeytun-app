<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { GridViewIcon } from "@hugeicons/core-free-icons";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import { appTitle } from "$lib/core/connections";
  import { splitFlag } from "$lib/core/server-view";
  import type { UsageDetail } from "$lib/core/types";
  import { flowLayout, REST, type FlowRibbon, type WayRow } from "$lib/core/usage-month";
  import { formatBytes } from "$lib/utils";
  import { usageView as view } from "./view.svelte";

  let { detail, ways }: { detail: UsageDetail; ways: WayRow[] } = $props();

  let height = $state(0);
  let width = $state(0);
  const layout = $derived(flowLayout(detail, ways, Math.max(0, height)));

  const BAR = 8;
  /** A band that keeps its own thickness at each end. */
  function band({ y0, h0, y1, h1 }: FlowRibbon) {
    const from = BAR + 2;
    const to = width - BAR - 2;
    const mid = (from + to) / 2;
    return (
      `M${from},${y0} C${mid},${y0} ${mid},${y1} ${to},${y1} ` +
      `L${to},${y1 + h1} C${mid},${y1 + h1} ${mid},${y0 + h0} ${from},${y0 + h0} Z`
    );
  }

  /** The app or group under the pointer; only its bands stay bright. */
  let focus = $state<{ side: "from" | "to"; at: number } | null>(null);
  const isDim = (ribbon: FlowRibbon) => focus !== null && ribbon[focus.side] !== focus.at;
  const open = (tab: "apps" | "groups", key: string) => view.show(tab, key === REST ? null : key);
</script>

<div class="flex min-h-0 flex-1 text-[13px]">
  <div class="relative w-41 shrink-0">
    {#each layout.apps as app, i (app.key)}
      <button
        type="button"
        class="focus-visible:ring-ring absolute start-0 flex h-7 w-full -translate-y-1/2 items-center gap-2.5 rounded-lg pe-3 text-start outline-none focus-visible:ring-2"
        style:top="{app.labelY}px"
        onclick={() => open("apps", app.key)}
        onpointerenter={() => (focus = { side: "from", at: i })}
        onpointerleave={() => (focus = null)}
      >
        {#if app.rest > 0}
          <HugeiconsIcon icon={GridViewIcon} class="text-muted-foreground size-5 shrink-0 p-0.5" />
        {:else}
          <ProcessIcon name={app.name} class="size-5 shrink-0" />
        {/if}
        <span class="min-w-0 flex-1 truncate font-medium">{app.rest > 0 ? app.name : appTitle(app.name)}</span>
        <span class="text-muted-foreground shrink-0 text-xs tabular-nums">{formatBytes(app.bytes)}</span>
      </button>
    {/each}
  </div>

  <div class="min-w-0 flex-1" bind:clientHeight={height} bind:clientWidth={width}>
    {#if width > 0 && height > 0}
      <svg
        {width}
        {height}
        class="reveal-x block"
        role="img"
        aria-label="How much each app sent through each group"
      >
        {#each layout.ribbons as ribbon (ribbon.key)}
          <path
            d={band(ribbon)}
            class="transition-opacity {ribbon.direct ? 'fill-chart-2' : 'fill-chart-1'}"
            opacity={isDim(ribbon) ? 0.08 : focus ? 0.5 : 0.3}
          />
        {/each}
        {#each layout.apps as node (node.key)}
          <rect y={node.y} width={BAR} height={node.height} rx={Math.min(3, node.height / 2)} class="fill-chart-3" />
        {/each}
        {#each layout.ways as node (node.key)}
          <rect
            x={width - BAR}
            y={node.y}
            width={BAR}
            height={node.height}
            rx={Math.min(3, node.height / 2)}
            class={node.direct ? "fill-chart-2" : "fill-chart-1"}
          />
        {/each}
      </svg>
    {/if}
  </div>

  <div class="relative w-29 shrink-0">
    {#each layout.ways as way, i (way.key)}
      <button
        type="button"
        class="focus-visible:ring-ring absolute start-0 w-full -translate-y-1/2 rounded-lg ps-3 text-start leading-4.5 outline-none focus-visible:ring-2"
        style:top="{way.labelY}px"
        onclick={() => open("groups", way.key)}
        onpointerenter={() => (focus = { side: "to", at: i })}
        onpointerleave={() => (focus = null)}
      >
        <span class="block truncate font-medium" title={way.name}>{splitFlag(way.name).name}</span>
        <span class="text-muted-foreground block text-xs tabular-nums">{formatBytes(way.bytes)}</span>
      </button>
    {/each}
  </div>
</div>
