<script lang="ts">
  import { slidingRows } from "$lib/actions/sliding-highlight";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, Link04Icon, ReloadIcon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { agoText, countOf, dataUsed, endDate } from "$lib/core/server-view";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { serversView as view } from "./view.svelte";

  let { query, selected }: { query: string; selected: string | null } = $props();

  const rows = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const { source_id } of profileStore.proxies) {
      if (source_id) counts.set(source_id, (counts.get(source_id) ?? 0) + 1);
    }
    return subscriptionsStore.sources.map((source) => {
      const count = counts.get(source.id) ?? 0;
      const ago = agoText(source.last_success_at);
      return {
        source,
        line: source.last_error
          ? `${count ? countOf(count, "server") : "No servers"}, could not be updated`
          : `${countOf(count, "server")}, ${ago ? `updated ${ago}` : "not updated yet"}`,
        data: dataUsed(source.userinfo),
        end: endDate(source.userinfo),
      };
    });
  });
  const shown = $derived.by(() => {
    const words = query.trim().toLowerCase();
    return words ? rows.filter((r) => r.source.settings.name.toLowerCase().includes(words)) : rows;
  });
</script>

{#if subscriptionsStore.loading && rows.length === 0}
  <div class="flex justify-center py-16"><Spinner class="text-muted-foreground size-5" /></div>
{:else if rows.length === 0}
  <div class="flex flex-1 flex-col items-center justify-center gap-2 py-16 text-center">
    <span class="bg-muted mb-3 flex size-14 items-center justify-center rounded-2xl">
      <HugeiconsIcon icon={Link04Icon} class="text-muted-foreground size-7" />
    </span>
    <h2 class="text-xl font-semibold tracking-tight">No subscriptions</h2>
    <p class="text-muted-foreground text-[13px]">Paste the link from your provider to add all its servers.</p>
    <Button size="lg" class="mt-4" onclick={() => (view.panel = { kind: "subscription-add" })}>
      <HugeiconsIcon icon={Add01Icon} />
      Add subscription
    </Button>
  </div>
{:else}
  <div use:slidingRows class="flex flex-col">
    {#each shown as { source, line, data, end } (source.id)}
      {@const refreshing = subscriptionsStore.isRefreshing(source.id)}
      {@const full = (data?.percent ?? 0) >= 100}
      <div
        data-row={source.id}
        class="relative flex h-16 shrink-0 items-center gap-3.5 rounded-2xl px-3 text-[13px]"
        data-item
        data-active={source.id === selected || undefined}
      >
        <!-- The whole row opens it; the update button sits above. -->
        <button
          type="button"
          aria-label="Show {source.settings.name}"
          aria-current={source.id === selected}
          onclick={() => (view.panel = { kind: "subscription", id: source.id })}
          class="focus-visible:ring-ring absolute inset-0 rounded-2xl outline-none focus-visible:ring-2 focus-visible:ring-inset"
        ></button>
        <span class="bg-muted flex size-9 shrink-0 items-center justify-center rounded-[10px]">
          <HugeiconsIcon icon={Link04Icon} class="text-muted-foreground size-5" />
        </span>
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <span class="truncate font-medium">{source.settings.name}</span>
            {#if source.unread_summary}
              <span class="bg-primary size-2 shrink-0 rounded-full" title="It was updated"></span>
            {/if}
          </div>
          <div class="truncate text-xs {source.last_error ? 'text-destructive' : 'text-muted-foreground'}">{line}</div>
        </div>
        {#if data || end}
          <div class="w-42 shrink-0">
            <div class="flex justify-between gap-2 text-xs">
              <span>{data?.short ?? ""}</span>
              <span class={end?.ended ? "text-destructive" : end && end.days < 7 ? "text-warning" : "text-muted-foreground"}>
                {end?.left ?? "No end date"}
              </span>
            </div>
            {#if data && data.percent !== null}
              <div class="bg-background mt-1.5 h-1.5 overflow-hidden rounded-full" aria-hidden="true">
                <div
                  class="h-full rounded-full {full ? 'bg-destructive' : data.percent >= 85 ? 'bg-warning' : 'bg-primary'}"
                  style="width: {data.percent}%"
                ></div>
              </div>
            {/if}
          </div>
        {/if}
        <Button
          variant="ghost"
          size="icon-sm"
          class="relative"
          aria-label="Update {source.settings.name}"
          title="Update now"
          disabled={refreshing}
          onclick={() => void view.updateSubscription(source)}
        >
          {#if refreshing}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={ReloadIcon} />{/if}
        </Button>
      </div>
    {:else}
      <p class="text-muted-foreground py-16 text-center text-[13px]">Nothing matches “{query.trim()}”</p>
    {/each}
  </div>
{/if}
