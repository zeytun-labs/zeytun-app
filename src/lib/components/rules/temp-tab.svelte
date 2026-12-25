<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Clock01Icon, Search01Icon } from "@hugeicons/core-free-icons";
  import { ruleLook, timeLeft } from "$lib/core/rules";
  import Nothing from "./nothing.svelte";
  import Place from "./place.svelte";
  import { placeName } from "./places";
  import RowList from "./row-list.svelte";
  import RuleIcon from "./rule-icon.svelte";
  import { rulesView as view, type Item, type RowId } from "./view.svelte";

  let {
    query,
    now,
    selected,
    onclear,
  }: { query: string; now: number; selected: RowId | null; onclear: () => void } = $props();

  type TempItem = Extract<Item, { list: "temp" }>;
  const words = $derived(query.trim().toLowerCase());
  const all = $derived(view.items.filter((item): item is TempItem => item.list === "temp"));
  const items = $derived(
    all.filter(
      ({ rule, name }) =>
        !words ||
        `${name} ${rule.value} ${rule.comment} ${placeName(rule.outbound)}`.toLowerCase().includes(words),
    ),
  );
</script>

{#if all.length === 0}
  <Nothing
    icon={Clock01Icon}
    title="No temporary rules"
    text="Use one when you need a change for a few hours."
    action="New temporary rule"
    onclick={() => (view.panel = { kind: "new" })}
  />
{:else if items.length === 0}
  <Nothing icon={Search01Icon} title="Nothing matches “{query.trim()}”" action="Clear search" onclick={onclear} />
{:else}
  <RowList
    {view}
    isOff={({ rule }) => rule.enabled === false}
    {items}
    rowHeight={48}
    label="Temporary rules"
    {selected}
    movable={items.length === all.length && all.length > 1}
  >
    {#snippet icon({ rule })}<RuleIcon {rule} />{/snippet}
    {#snippet detail({ rule })}
      {@const look = ruleLook(rule)}
      {@const left = timeLeft(rule, now)}
      <span class="flex min-w-0 flex-1 items-baseline gap-2" title={rule.value}>
        <span class="truncate text-[13px] font-medium">{look.name}</span>
        <span class="text-muted-foreground min-w-0 shrink-[4] truncate text-xs">{look.type}</span>
      </span>
      <span class="flex shrink-0 items-center gap-1.5 text-xs tabular-nums {left.soon ? 'text-warning' : 'text-muted-foreground'}">
        <HugeiconsIcon icon={Clock01Icon} class="size-3.5" />
        {left.text}
      </span>
    {/snippet}
    {#snippet end({ rule })}<Place to={rule.outbound} orphaned={rule.orphaned} />{/snippet}
  </RowList>
{/if}
