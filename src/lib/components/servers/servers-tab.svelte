<script lang="ts">
  import { slidingPills, slidingRows } from "$lib/actions/sliding-highlight";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, InternetIcon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { protocolLabel, splitFlag } from "$lib/core/server-view";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import Flag from "./flag.svelte";
  import Latency from "./latency.svelte";
  import { serversView as view } from "./view.svelte";

  let {
    query,
    selected,
    used,
  }: { query: string; selected: string | null; used: string | undefined } = $props();

  const MANUAL = "manual";
  const names = $derived(new Map(subscriptionsStore.sources.map((s) => [s.id, s.settings.name])));
  const rows = $derived(
    profileStore.proxies
      .filter((p) => p.protocol !== "chain")
      .map((proxy) => {
        const origin = proxy.origin === "subscription" ? (proxy.source_id ?? "") : MANUAL;
        return {
          proxy,
          origin,
          from: origin === MANUAL ? "Added by hand" : (names.get(origin) ?? "Subscription"),
          ...splitFlag(proxy.title),
        };
      }),
  );

  const filters = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const row of rows) counts.set(row.origin, (counts.get(row.origin) ?? 0) + 1);
    const list = [...names].map(([id, label]) => ({ id: id as string | null, label, count: counts.get(id) ?? 0 }));
    list.push({ id: MANUAL, label: "Added by hand", count: counts.get(MANUAL) ?? 0 });
    return [{ id: null, label: "All", count: rows.length }, ...list.filter((f) => f.count > 0)];
  });
  // A filter whose servers are gone falls back to all of them.
  const filter = $derived(filters.some((f) => f.id === view.filter) ? view.filter : null);

  const shown = $derived.by(() => {
    const words = query.trim().toLowerCase();
    return rows.filter(
      (row) =>
        (filter === null || row.origin === filter) &&
        (!words ||
          row.name.toLowerCase().includes(words) ||
          row.proxy.protocol.toLowerCase().includes(words) ||
          !!row.proxy.config?.address?.toLowerCase().includes(words)),
    );
  });
</script>

{#if rows.length === 0}
  <div class="flex flex-1 flex-col items-center justify-center gap-2 py-16 text-center">
    <span class="bg-muted mb-3 flex size-14 items-center justify-center rounded-2xl">
      <HugeiconsIcon icon={InternetIcon} class="text-muted-foreground size-7" />
    </span>
    <h2 class="text-xl font-semibold tracking-tight">No servers yet</h2>
    <p class="text-muted-foreground max-w-80 text-[13px]">Paste a link from your provider, or a single server link.</p>
    <Button size="lg" class="mt-4" onclick={() => (view.panel = { kind: "server-add" })}>
      <HugeiconsIcon icon={Add01Icon} />
      Add a server
    </Button>
  </div>
{:else}
  {#if filters.length > 2}
    <div class="bg-card sticky top-0 z-10 px-3 pb-3">
      <div use:slidingPills role="group" aria-label="Show servers from" class="bg-muted flex w-fit max-w-full gap-0.5 overflow-x-auto rounded-full p-1 [scrollbar-width:none]">
        {#each filters as item (item.id)}
          <button
            type="button"
            aria-pressed={item.id === filter}
            onclick={() => (view.filter = item.id)}
            class="focus-visible:ring-ring h-6.5 shrink-0 rounded-full px-3 text-xs font-medium outline-none transition-colors focus-visible:ring-2 data-[blob-on]:text-primary-foreground {item.id === filter
              ? ''
              : 'text-muted-foreground hover:text-foreground'}"
            data-item
            data-active={item.id === filter || undefined}
          >
            {item.label} <span class="tabular-nums">{item.count}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
  <div use:slidingRows class="flex flex-col">
    {#each shown as { proxy, flag, name, from } (proxy.tag)}
      <button
        type="button"
        data-row={proxy.tag}
        data-item
        data-active={proxy.tag === selected || undefined}
        aria-current={proxy.tag === selected}
        onclick={() => (view.panel = { kind: "server", tag: proxy.tag })}
        ondblclick={() => {
          if (proxy.enabled) void view.use(proxy.tag);
        }}
        class="focus-visible:ring-ring flex h-11.5 w-full shrink-0 items-center gap-3 rounded-2xl px-3 text-start text-[13px] outline-none [contain-intrinsic-size:auto_46px] [content-visibility:auto] focus-visible:ring-2 focus-visible:ring-inset {proxy.available ? '' : 'opacity-60'}"
      >
        <Flag {flag} />
        <span class="flex min-w-0 flex-1 items-center gap-2">
          <span class="truncate font-medium" title={name}>{name}</span>
          <span class="text-muted-foreground shrink-0">{protocolLabel(proxy.protocol)}</span>
          {#if proxy.tag === used}
            <span class="bg-primary-tint shrink-0 rounded-full px-2 py-px text-[11px]">In use</span>
          {/if}
        </span>
        <span class="text-muted-foreground w-28 shrink-0 truncate">{from}</span>
        <span class="w-18 shrink-0 text-end"><Latency {proxy} /></span>
      </button>
    {:else}
      <p class="text-muted-foreground py-16 text-center text-[13px]">Nothing matches “{query.trim()}”</p>
    {/each}
  </div>
{/if}
