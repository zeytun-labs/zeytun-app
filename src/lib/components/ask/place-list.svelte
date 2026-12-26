<script lang="ts">
  // "Where should it go?": every group, Direct and Block.
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import Dot from "$lib/components/rules/dot.svelte";
  import { groupTags, placeHint, placeName } from "$lib/components/rules/places";
  import { WELL } from "$lib/components/servers/look";
  import Mark from "$lib/components/servers/mark.svelte";

  let {
    value,
    live,
    onpick,
  }: { value: string; live: Record<string, string>; onpick: (tag: string) => void } = $props();

  const tags = $derived([...new Set([...groupTags(), "direct", "block"])]);
</script>

<div use:slidingChoices role="radiogroup" aria-label="Where should it go?" class="{WELL} thin-scroll max-h-[21rem]">
  {#each tags as tag (tag)}
    {@const on = tag === value}
    <button
      type="button"
      role="radio"
      aria-checked={on}
      onclick={() => onpick(tag)}
      class="focus-visible:ring-ring flex min-h-13 w-full items-center gap-3 rounded-2xl px-3.5 py-2 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
    >
      <Dot to={tag} />
      <span class="min-w-0 flex-1">
        <span class="block truncate text-[13px] font-medium">{tag === "block" ? "Block" : placeName(tag)}</span>
        <span class="text-muted-foreground block truncate text-xs">{placeHint(tag, live)}</span>
      </span>
      <Mark {on} />
    </button>
  {/each}
</div>
