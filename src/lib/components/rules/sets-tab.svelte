<script lang="ts">
  import { Layers01Icon, Search01Icon } from "@hugeicons/core-free-icons";
  import Nothing from "./nothing.svelte";
  import Place from "./place.svelte";
  import { placeName } from "./places";
  import RowList from "./row-list.svelte";
  import SetIcon from "./set-icon.svelte";
  import { setState } from "./sets";
  import { rulesView as view, type Item, type RowId } from "./view.svelte";

  let {
    query,
    now,
    selected,
    onclear,
  }: { query: string; now: number; selected: RowId | null; onclear: () => void } = $props();

  type SetItem = Extract<Item, { list: "rulesets" }>;
  const words = $derived(query.trim().toLowerCase());
  const all = $derived(view.items.filter((item): item is SetItem => item.list === "rulesets"));
  const items = $derived(
    all.filter(
      ({ set, name }) =>
        !words ||
        `${name} ${set.source} ${set.comment ?? ""} ${placeName(set.action)}`.toLowerCase().includes(words),
    ),
  );
</script>

{#if all.length === 0}
  <Nothing
    icon={Layers01Icon}
    title="No rule sets"
    text="A rule set is a ready list of websites, used as one rule."
    action="Add a rule set"
    onclick={() => (view.panel = { kind: "new" })}
  />
{:else if items.length === 0}
  <Nothing icon={Search01Icon} title="Nothing matches “{query.trim()}”" action="Clear search" onclick={onclear} />
{:else}
  <RowList
    {view}
    isOff={({ set }) => set.enabled === false}
    {items}
    rowHeight={56}
    label="Rule sets"
    {selected}
    movable={items.length === all.length && all.length > 1}
  >
    {#snippet icon({ set })}<SetIcon action={set.action} failed={setState(set, now).failed} />{/snippet}
    {#snippet detail({ set, name })}
      {@const state = setState(set, now)}
      <span class="min-w-0 flex-1">
        <span class="block truncate text-[13px] font-medium">{name}</span>
        <span
          class="block truncate text-xs {state.failed ? 'text-destructive' : 'text-muted-foreground'} {state.working
            ? 'animate-pulse'
            : ''}">{state.text}</span
        >
      </span>
    {/snippet}
    {#snippet end({ set })}<Place to={set.action} />{/snippet}
  </RowList>
{/if}
