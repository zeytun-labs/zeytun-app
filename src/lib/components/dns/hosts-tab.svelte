<script lang="ts">
  import { EthernetPortIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import RowList from "$lib/components/rules/row-list.svelte";
  import DnsIcon from "./dns-icon.svelte";
  import { dnsView as view, type HostItem } from "./view.svelte";

  let { query, selected, onclear }: { query: string; selected: string | number | null; onclear: () => void } = $props();

  const words = $derived(query.trim().toLowerCase());
  const all = $derived(view.items.filter((item): item is HostItem => item.list === "hosts"));
  const items = $derived(all.filter(({ host }) => `${host.domain} ${host.addresses.join(" ")}`.includes(words)));
</script>

{#if all.length === 0}
  <Nothing
    icon={EthernetPortIcon}
    title="No names yet"
    text="Give a device or website an address of your choice, like nas.home."
    action="Add name"
    onclick={() => (view.panel = { kind: "new" })}
  />
{:else if items.length === 0}
  <Nothing icon={Search01Icon} title="Nothing matches “{query.trim()}”" action="Clear search" onclick={onclear} />
{:else}
  <RowList {view} {items} isOff={({ host }) => !host.enabled} rowHeight={44} label="Local hosts" {selected} movable={false}>
    {#snippet icon()}<DnsIcon icon={EthernetPortIcon} />{/snippet}
    {#snippet detail({ host })}
      <span class="min-w-0 flex-1 truncate text-[13px] font-medium" title={host.domain}>{host.domain}</span>
    {/snippet}
    {#snippet end({ host })}
      <span class="text-muted-foreground truncate tabular-nums" title={host.addresses.join(", ")}>{host.addresses[0]}</span>
      {#if host.addresses.length > 1}
        <span class="text-muted-foreground shrink-0 text-xs">+{host.addresses.length - 1}</span>
      {/if}
    {/snippet}
  </RowList>
{/if}
