<script lang="ts">
  import { GlobeIcon, Route01Icon, Search01Icon } from "@hugeicons/core-free-icons";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import RowList from "$lib/components/rules/row-list.svelte";
  import { defaultServer, dnsName, dnsRuleLook } from "$lib/core/dns";
  import DnsIcon from "./dns-icon.svelte";
  import { dnsView as view, type RuleItem } from "./view.svelte";
  import Way from "./way.svelte";

  let { query, selected, onclear }: { query: string; selected: string | number | null; onclear: () => void } = $props();

  const words = $derived(query.trim().toLowerCase());
  const all = $derived(view.items.filter((item): item is RuleItem => item.list === "rules"));
  const items = $derived(
    all.filter(({ name, rule }) =>
      `${name} ${rule.comment ?? ""} ${dnsName(rule.target, view.servers)}`.toLowerCase().includes(words),
    ),
  );
</script>

{#if all.length === 0}
  <Nothing
    icon={GlobeIcon}
    title="No DNS rules"
    text="Every name is looked up by {dnsName(defaultServer(view.dns), view.servers)}."
    action="New rule"
    onclick={() => (view.panel = { kind: "new" })}
  />
{:else if items.length === 0}
  <Nothing icon={Search01Icon} title="Nothing matches “{query.trim()}”" action="Clear search" onclick={onclear} />
{:else}
  <RowList
    {view}
    {items}
    isOff={({ rule }) => !rule.enabled}
    rowHeight={44}
    label="DNS rules"
    {selected}
    numbered
    movable={items.length === all.length && all.length > 1}
  >
    {#snippet icon({ rule })}<DnsIcon icon={rule.kind === "ruleset" ? Route01Icon : GlobeIcon} />{/snippet}
    {#snippet detail({ rule })}
      {@const look = dnsRuleLook(rule, view.sets)}
      <span class="flex min-w-0 flex-1 items-baseline gap-2" title={look.name}>
        <span class="truncate text-[13px] font-medium">{look.name}</span>
        <span class="text-muted-foreground min-w-0 shrink-[4] truncate text-xs">{look.type}</span>
      </span>
    {/snippet}
    {#snippet end({ rule })}<Way tag={rule.target} show="server" />{/snippet}
  </RowList>
{/if}
