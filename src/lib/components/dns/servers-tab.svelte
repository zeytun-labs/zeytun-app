<script lang="ts">
  import { slidingRows } from "$lib/actions/sliding-highlight";
  import { ComputerIcon, EthernetPortIcon, GlobeIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import { defaultServer, isNearby, LOCAL_NAME } from "$lib/core/dns";
  import { LOCAL_DNS_SERVER_TAG } from "$lib/core/dns-servers";
  import DnsIcon from "./dns-icon.svelte";
  import { dnsView as view } from "./view.svelte";
  import Way from "./way.svelte";

  let { query, selected, onclear }: { query: string; selected: string | number | null; onclear: () => void } = $props();

  const words = $derived(query.trim().toLowerCase());
  const rows = $derived(
    [
      ...view.servers.map(({ tag, name, address }) => ({
        tag,
        name,
        detail: address,
        icon: isNearby(address) ? EthernetPortIcon : GlobeIcon,
      })),
      { tag: LOCAL_DNS_SERVER_TAG, name: LOCAL_NAME, detail: "The DNS set in your system", icon: ComputerIcon },
    ].filter((row) => `${row.name} ${row.detail}`.toLowerCase().includes(words)),
  );
</script>

<ul use:slidingRows aria-label="DNS servers">
  {#each rows as row (row.tag)}
    <li>
      <button
        type="button"
        aria-current={selected === row.tag ? "true" : undefined}
        onclick={() => (view.panel = { kind: "open", id: row.tag })}
        class="focus-visible:ring-ring flex h-14 w-full items-center gap-3 rounded-2xl px-3 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
        data-item
        data-active={selected === row.tag || undefined}
      >
        <DnsIcon icon={row.icon} size="row" />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-[13px] font-medium">{row.name}</span>
          <span class="text-muted-foreground block truncate text-xs" title={row.detail}>{row.detail}</span>
        </span>
        {#if defaultServer(view.dns) === row.tag}
          <span class="bg-muted text-muted-foreground rounded-full px-2.5 py-1 text-xs">Default</span>
        {/if}
        <span class="flex w-[clamp(6rem,20%,9rem)] shrink-0 items-center gap-2 text-[13px]"><Way tag={row.tag} show="way" /></span>
      </button>
    </li>
  {/each}
</ul>
{#if rows.length === 0}
  <Nothing icon={Search01Icon} title="Nothing matches “{query.trim()}”" action="Clear search" onclick={onclear} />
{/if}
