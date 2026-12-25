<script lang="ts">
  import { LATENCY_THRESHOLDS } from "$lib/core/constants";
  import type { Proxy } from "$lib/core/types";
  import { latencyStore } from "$lib/stores/latency.svelte";

  let { proxy }: { proxy: Proxy | null | undefined } = $props();

  const ms = $derived(proxy ? latencyStore.getLatencyMs(proxy) : undefined);
  const testing = $derived(proxy ? latencyStore.isTestingProxy(proxy.tag) : false);
  const color = $derived(
    !ms
      ? "text-destructive"
      : ms < LATENCY_THRESHOLDS.GOOD
        ? ""
        : ms < LATENCY_THRESHOLDS.FAIR
          ? "text-warning"
          : "text-destructive",
  );
</script>

{#if testing}
  <span class="text-muted-foreground animate-pulse">testing</span>
{:else if ms !== undefined}
  <span class="tabular-nums {color}">{ms ? `${ms} ms` : "No answer"}</span>
{/if}
