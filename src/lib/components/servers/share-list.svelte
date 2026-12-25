<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { MinusSignIcon, Add01Icon } from "@hugeicons/core-free-icons";
  import { sharePercents } from "$lib/core/groups";
  import { splitFlag } from "$lib/core/server-view";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Flag from "./flag.svelte";
  import { WELL } from "./look";

  let {
    tags,
    weights,
    onchange,
  }: {
    tags: string[];
    weights: Record<string, number>;
    /** Without it the shares only show. */
    onchange?: (tag: string, weight: number) => void;
  } = $props();

  const MAX = 100;
  const percents = $derived(sharePercents(tags.map((tag) => weights[tag] ?? 1)));
  const rows = $derived(
    tags.map((tag, i) => ({
      tag,
      ...splitFlag(profileStore.getMemberName(tag)),
      weight: weights[tag] ?? 1,
      percent: percents[i],
      // Neighbours differ enough to tell apart, without other colors.
      fade: 1 - (i % 4) * 0.22,
    })),
  );
</script>

<div class="flex flex-col gap-3">
  <div class="flex h-3.5 gap-0.75" aria-hidden="true">
    {#each rows as row (row.tag)}
      <span
        class="bg-primary min-w-1 rounded transition-[flex-grow] duration-200 motion-reduce:transition-none"
        style="flex: {row.weight} 1 0; opacity: {row.fade}"
      ></span>
    {/each}
  </div>
  <div class={WELL}>
    {#each rows as row (row.tag)}
      <div class="flex h-13 items-center gap-3 px-3">
        <Flag flag={row.flag} />
        <div class="min-w-0 flex-1">
          <div class="truncate text-[13px]">{row.name}</div>
          <div class="text-muted-foreground text-xs tabular-nums">{row.percent}% of connections</div>
        </div>
        {#if onchange}
          <div class="bg-muted flex shrink-0 items-center rounded-full p-0.5" role="group" aria-label="Share of {row.name}">
            <button
              type="button"
              aria-label="Less"
              disabled={row.weight <= 1}
              onclick={() => onchange(row.tag, row.weight - 1)}
              class="bg-card focus-visible:ring-ring flex size-6.5 items-center justify-center rounded-full outline-none focus-visible:ring-2 disabled:opacity-40"
            >
              <HugeiconsIcon icon={MinusSignIcon} class="size-3.5" />
            </button>
            <span class="w-8 text-center text-[13px] tabular-nums">{row.weight}</span>
            <button
              type="button"
              aria-label="More"
              disabled={row.weight >= MAX}
              onclick={() => onchange(row.tag, row.weight + 1)}
              class="bg-card focus-visible:ring-ring flex size-6.5 items-center justify-center rounded-full outline-none focus-visible:ring-2 disabled:opacity-40"
            >
              <HugeiconsIcon icon={Add01Icon} class="size-3.5" />
            </button>
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>
