<script lang="ts">
  // Where a rule sends things: a group, one server, or no server at all.
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { slide } from "svelte/transition";
  import { prefersReducedMotion } from "svelte/motion";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowDown01Icon } from "@hugeicons/core-free-icons";
  import { WELL } from "$lib/components/servers/look";
  import Mark from "$lib/components/servers/mark.svelte";
  import PickList from "$lib/components/servers/pick-list.svelte";
  import { whereOf } from "$lib/core/rules";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Dot from "./dot.svelte";
  import { groupTags, placeHint, placeName } from "./places";

  let {
    value,
    live,
    label = "Goes through",
    block = true,
    onpick,
  }: {
    /** Null when nothing is chosen yet. */
    value: string | null;
    live: Record<string, string>;
    label?: string;
    /** Not everything can be blocked. */
    block?: boolean;
    onpick: (tag: string) => void;
  } = $props();

  let serversOpen = $state(false);

  const groups = $derived(groupTags());
  const servers = $derived(
    profileStore.proxies.filter((proxy) => proxy.enabled && proxy.available).map((proxy) => proxy.tag),
  );
  // One server, or something that was deleted, needs a row of its own.
  const single = $derived(
    value && whereOf(value) === "server" && !groups.includes(value) ? value : null,
  );
  const rows = $derived([...groups, ...(single ? [single] : []), "direct", ...(block ? ["block"] : [])]);
</script>

<div>
  <h3 class="mb-2.5 text-[13px] font-medium">{label}</h3>
  <div class={WELL}>
    <div use:slidingChoices role="radiogroup" aria-label={label}>
      {#each rows as tag (tag)}
        {@const on = tag === value}
        <button
          type="button"
          role="radio"
          aria-checked={on}
          onclick={() => !on && onpick(tag)}
          class="focus-visible:ring-ring flex min-h-12.5 w-full items-center gap-3 rounded-2xl px-3 py-1.5 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
        >
          <Dot to={tag} />
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13px]">{placeName(tag)}</span>
            <span class="text-muted-foreground block truncate text-xs">{placeHint(tag, live)}</span>
          </span>
          <Mark {on} />
        </button>
      {/each}
    </div>
    {#if servers.length > 0}
      <button
        type="button"
        aria-expanded={serversOpen}
        onclick={() => (serversOpen = !serversOpen)}
        class="text-muted-foreground hover:text-foreground focus-visible:ring-ring flex h-10 w-full items-center justify-between rounded-2xl px-3 text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-inset"
      >
        Always one server
        <HugeiconsIcon
          icon={ArrowDown01Icon}
          class="size-4 transition-transform {serversOpen ? 'rotate-180' : ''}"
        />
      </button>
    {/if}
  </div>
  {#if serversOpen}
    <div class="mt-2" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 180 }}>
      <PickList
        tags={servers}
        chosen={(tag) => tag === value}
        label="Servers"
        onpick={(tag) => {
          serversOpen = false;
          if (tag !== value) onpick(tag);
        }}
      />
    </div>
  {/if}
</div>
