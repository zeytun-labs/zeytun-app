<script lang="ts">
  import { Route01Icon, Search01Icon } from "@hugeicons/core-free-icons";
  import type { Where } from "$lib/core/rules";
  import { ruleLook, whereOf } from "$lib/core/rules";
  import Nothing from "./nothing.svelte";
  import Place from "./place.svelte";
  import { placeName } from "./places";
  import RowList from "./row-list.svelte";
  import RuleIcon from "./rule-icon.svelte";
  import { rulesView as view, type Item, type RowId } from "./view.svelte";

  let {
    query,
    where,
    selected,
    onclear,
  }: { query: string; where: Where | null; selected: RowId | null; onclear: () => void } = $props();

  type RuleItem = Extract<Item, { list: "rules" }>;
  const words = $derived(query.trim().toLowerCase());
  const all = $derived(view.items.filter((item): item is RuleItem => item.list === "rules"));
  const items = $derived(
    all.filter(
      ({ rule, name }) =>
        (!where || whereOf(rule.outbound) === where) &&
        (!words ||
          `${name} ${rule.value} ${rule.comment} ${placeName(rule.outbound)}`.toLowerCase().includes(words)),
    ),
  );
</script>

{#if all.length === 0}
  <Nothing
    icon={Route01Icon}
    title="No rules yet"
    text="Everything uses {placeName(view.last?.outbound ?? 'direct')}. Add a rule to send an app or website somewhere else."
    action="New rule"
    onclick={() => (view.panel = { kind: "new" })}
  />
{:else if items.length === 0}
  <Nothing
    icon={Search01Icon}
    title={words ? `Nothing matches “${query.trim()}”` : "No rules like this"}
    action={words ? "Clear search" : "Show all"}
    onclick={onclear}
  />
{:else}
  <RowList
    {view}
    isOff={({ rule }) => rule.enabled === false}
    {items}
    rowHeight={44}
    label="Rules"
    {selected}
    numbered
    movable={items.length === all.length && all.length > 1}
  >
    {#snippet icon({ rule })}<RuleIcon {rule} />{/snippet}
    {#snippet detail({ rule })}
      {@const look = ruleLook(rule)}
      <span class="flex min-w-0 flex-1 items-baseline gap-2" title={rule.value}>
        <span class="truncate text-[13px] font-medium">{look.name}</span>
        <span class="text-muted-foreground min-w-0 shrink-[4] truncate text-xs">{look.type}</span>
      </span>
    {/snippet}
    {#snippet end({ rule })}<Place to={rule.outbound} orphaned={rule.orphaned} />{/snippet}
  </RowList>
{/if}
