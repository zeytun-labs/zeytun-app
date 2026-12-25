<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { agoText, countOf } from "$lib/core/server-view";
  import type { SubscriptionSource } from "$lib/core/types";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import Panel from "./panel.svelte";
  import { serversView as view } from "./view.svelte";

  let { source }: { source: SubscriptionSource } = $props();

  const summary = $derived(source.last_sync_summary);
  const counts = $derived(
    summary
      ? [
          { value: summary.proxies_added, label: "added" },
          { value: summary.proxies_removed, label: "removed" },
          { value: summary.proxies_kept, label: "kept" },
        ]
      : [],
  );

  $effect(() => {
    if (source.unread_summary) {
      void subscriptionsStore.markSummaryRead(source.id).catch(() => {});
    }
  });
</script>

<Panel
  title="{source.settings.name} was updated"
  subtitle={agoText(summary?.at_unix_ms) ?? undefined}
  onclose={() => (view.panel = { kind: "subscription", id: source.id })}
>
  {#if summary}
    <div class="grid grid-cols-3 gap-2.5">
      {#each counts as item (item.label)}
        <div class="bg-background border-border rounded-[20px] border px-4 py-3">
          <div class="text-2xl font-semibold tracking-tight tabular-nums">{item.value}</div>
          <div class="text-muted-foreground text-xs">{item.label}</div>
        </div>
      {/each}
    </div>
    {#if summary.proxies_updated}
      <p class="text-muted-foreground text-[13px]">
        {countOf(summary.proxies_updated, "server")} kept the name but got new settings.
      </p>
    {/if}
    {#if summary.rules_orphaned > 0}
      <p class="text-warning flex items-center gap-3 rounded-2xl bg-[color-mix(in_srgb,var(--warning)_16%,transparent)] px-4 py-3 text-[13px] leading-5">
        <HugeiconsIcon icon={Alert02Icon} class="size-5 shrink-0" />
        {countOf(summary.rules_orphaned, "rule")} used a removed server. {summary.rules_orphaned === 1 ? "It goes" : "They go"} Direct now.
      </p>
    {/if}
    {#if summary.errors.length > 0}
      <div class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-xs leading-5 select-text">
        {#each summary.errors as error, i (i)}<p class="break-words">{error}</p>{/each}
      </div>
    {/if}
  {:else}
    <p class="text-muted-foreground text-[13px]">Nothing has changed yet.</p>
  {/if}

  {#snippet footer()}
    {#if summary && summary.rules_orphaned > 0}
      <Button size="lg" href="/rule">Change those rules</Button>
    {:else}
      <Button
        variant="secondary"
        size="lg"
        onclick={() => {
          view.filter = source.id;
          view.open("servers");
        }}
      >
        Show its servers
      </Button>
    {/if}
  {/snippet}
</Panel>
