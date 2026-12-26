<script lang="ts">
  // One list for "pick one" and "pick several". Rows stay plain so a
  // subscription with hundreds of servers opens at once.
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Search01Icon } from "@hugeicons/core-free-icons";
  import { groupName, wayInfo, wayOf } from "$lib/core/groups";
  import { splitFlag } from "$lib/core/server-view";
  import type { Proxy, ProxyPolicy } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Flag from "./flag.svelte";
  import Latency from "./latency.svelte";
  import Mark from "./mark.svelte";
  import { WAY_ICONS, WELL } from "./look";

  let {
    tags,
    chosen,
    several = false,
    label,
    onpick,
  }: {
    tags: string[];
    chosen: (tag: string) => boolean;
    several?: boolean;
    label: string;
    /** Without it the list only shows. */
    onpick?: (tag: string) => void;
  } = $props();

  type Row = { tag: string; name: string; flag: string | null; proxy?: Proxy; policy?: ProxyPolicy };

  const rows = $derived.by(() => {
    const proxies = new Map(profileStore.proxies.map((p) => [p.tag, p]));
    const policies = new Map((profileStore.profile?.policies ?? []).map((p) => [p.tag, p]));
    return tags.map((tag): Row => {
      const proxy = proxies.get(tag);
      if (proxy) return { tag, proxy, ...splitFlag(proxy.title) };
      const policy = policies.get(tag);
      if (policy) return { tag, policy, flag: null, name: groupName(policy) };
      return { tag, flag: null, name: tag === "direct" ? "Direct" : tag === "block" ? "Block" : tag };
    });
  });

  let query = $state("");
  const shown = $derived.by(() => {
    const words = query.trim().toLowerCase();
    return words ? rows.filter((row) => row.name.toLowerCase().includes(words)) : rows;
  });
</script>

{#snippet content(row: Row)}
  {#if row.policy || row.proxy?.protocol === "chain"}
    {@const way = row.policy ? wayOf(row.policy) : "row"}
    <span class="flex w-6 shrink-0 justify-center">
      <HugeiconsIcon icon={WAY_ICONS[way]} class="text-muted-foreground size-4.5" />
    </span>
    <span class="min-w-0 flex-1 truncate text-start">{row.name}</span>
    <span class="text-muted-foreground shrink-0 text-xs">{wayInfo(way).label}</span>
  {:else}
    <Flag flag={row.flag} />
    <span class="min-w-0 flex-1 truncate text-start">{row.name}</span>
    <span class="shrink-0"><Latency proxy={row.proxy} /></span>
  {/if}
{/snippet}

<div class={WELL}>
  {#if rows.length > 8}
    <label class="text-muted-foreground flex h-10 items-center gap-2.5 px-3">
      <HugeiconsIcon icon={Search01Icon} class="size-4 shrink-0" />
      <input
        bind:value={query}
        aria-label="Search {label.toLowerCase()}"
        placeholder="Search"
        class="text-foreground placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
      />
    </label>
  {/if}
  <div use:slidingChoices role={several ? "group" : "radiogroup"} aria-label={label}>
    {#each shown as row (row.tag)}
      {@const on = chosen(row.tag)}
      {#if onpick}
        <button
          type="button"
          role={several ? "checkbox" : "radio"}
          aria-checked={on}
          onclick={() => onpick(row.tag)}
          class="focus-visible:ring-ring flex h-11 w-full items-center gap-3 rounded-2xl px-3 text-[13px] transition-colors outline-none [contain-intrinsic-size:auto_44px] [content-visibility:auto] focus-visible:ring-2 focus-visible:ring-inset {several &&
          on
            ? 'bg-primary-tint'
            : ''}"
          data-item
          data-active={(!several && on) || undefined}
        >
          {@render content(row)}
          <Mark {on} />
        </button>
      {:else}
        <div
          class="flex h-11 items-center gap-3 rounded-2xl px-3 text-[13px] [contain-intrinsic-size:auto_44px] [content-visibility:auto]"
          data-item
          data-active={on || undefined}
        >
          {@render content(row)}
        </div>
      {/if}
    {:else}
      <p class="text-muted-foreground px-3 py-4 text-center text-[13px]">
        {rows.length ? `Nothing matches “${query.trim()}”` : "No servers yet"}
      </p>
    {/each}
  </div>
</div>
