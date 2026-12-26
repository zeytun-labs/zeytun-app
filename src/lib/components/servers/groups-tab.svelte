<script lang="ts">
  import { slidingRows } from "$lib/actions/sliding-highlight";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { currentServer } from "$lib/core/current-server";
  import { groupName, wayInfo, wayOf, type GroupWay } from "$lib/core/groups";
  import { countOf, splitFlag } from "$lib/core/server-view";
  import type { Proxy } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Latency from "./latency.svelte";
  import { WAY_ICONS } from "./look";
  import { serversView as view } from "./view.svelte";

  let {
    query,
    selected,
    live,
  }: { query: string; selected: string | null; live: Record<string, string> } = $props();

  type Row = { tag: string; name: string; way: GroupWay; hint: string; now: string; proxy: Proxy | null };

  const rows = $derived.by((): Row[] => {
    const profile = profileStore.profile;
    if (!profile) return [];
    const titles = new Map(profile.proxies.map((p) => [p.tag, splitFlag(p.title).name]));
    const groups = profile.policies.map((policy): Row => {
      const way = wayOf(policy);
      const count = policy.members?.length ?? 0;
      const base = { tag: policy.tag, name: groupName(policy), way, hint: wayInfo(way).label };
      // These spread connections over all of them, so there is no single one.
      if (way !== "pick" && way !== "fastest" && way !== "failover") {
        return { ...base, now: countOf(count, "server"), proxy: null };
      }
      const server = currentServer(profile, live, policy.tag);
      if (server?.proxy) {
        return { ...base, now: splitFlag(server.name).name, proxy: server.proxy };
      }
      // It may point at a group that has no single server, or at nothing yet.
      const chosen = way === "pick" && server ? server.name : null;
      return {
        ...base,
        now: chosen ?? (count ? countOf(count, "server") : "No servers"),
        proxy: null,
      };
    });
    // The main group first, the rest in their own order.
    groups.sort((a, b) => Number(b.tag === DEFAULT_POLICY_TAG) - Number(a.tag === DEFAULT_POLICY_TAG));
    const chains = profile.proxies
      .filter((p) => p.protocol === "chain")
      .map((proxy): Row => {
        const path = proxy.config?.proxies ?? [];
        return {
          tag: proxy.tag,
          name: titles.get(proxy.tag) ?? proxy.title,
          way: "row",
          hint: path.length === 2 ? "Two servers in a row" : `${path.length} servers in a row`,
          now: path.map((tag) => titles.get(tag) ?? tag).join(", then "),
          proxy,
        };
      });
    return [...groups, ...chains];
  });
  const shown = $derived.by(() => {
    const words = query.trim().toLowerCase();
    return words ? rows.filter((r) => r.name.toLowerCase().includes(words)) : rows;
  });
  const inUse = $derived(profileStore.getDefaultPolicy()?.selected_member_tag);
</script>

<div use:slidingRows class="flex flex-col">
  {#each shown as row (row.tag)}
    <button
      type="button"
      data-row={row.tag} data-item data-active={row.tag === selected || undefined}
      aria-current={row.tag === selected}
      onclick={() => (view.panel = { kind: "group", tag: row.tag })}
      class="focus-visible:ring-ring flex h-15 w-full shrink-0 items-center gap-3 rounded-2xl px-3 text-start text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-inset"
    >
      <span class="bg-muted flex size-8 shrink-0 items-center justify-center rounded-[10px]">
        <HugeiconsIcon icon={WAY_ICONS[row.way]} class="text-muted-foreground size-4.5" />
      </span>
      <span class="min-w-0 flex-1">
        <span class="flex items-center gap-2">
          <span class="truncate font-medium">{row.name}</span>
          {#if row.tag === inUse}
            <span class="bg-primary-tint shrink-0 rounded-full px-2 py-px text-[11px]">In use</span>
          {/if}
        </span>
        <span class="text-muted-foreground block truncate text-xs">{row.hint}</span>
      </span>
      <span class="max-w-[42%] min-w-0 truncate" title={row.now}>{row.now}</span>
      <span class="w-16 shrink-0 text-end"><Latency proxy={row.proxy} /></span>
    </button>
  {:else}
    <p class="text-muted-foreground py-16 text-center text-[13px]">Nothing matches “{query.trim()}”</p>
  {/each}
</div>
