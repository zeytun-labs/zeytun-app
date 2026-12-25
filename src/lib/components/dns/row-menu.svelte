<script lang="ts">
  // One menu for the whole list, like on the Rules page.
  import type { Snippet } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ArrowUpBigIcon,
    CheckmarkSquare02Icon,
    Delete02Icon,
    PauseIcon,
    PencilEdit02Icon,
    PlayIcon,
  } from "@hugeicons/core-free-icons";
  import type { RowId } from "$lib/composables/row-picking.svelte";
  import * as ContextMenu from "$lib/components/ui/context-menu";
  import { dnsView as view } from "./view.svelte";

  let { children }: { children: Snippet } = $props();

  let target = $state<string | null>(null);
  const item = $derived(view.items.find((row) => row.id === target));
  const on = $derived(item ? (item.list === "rules" ? item.rule : item.host).enabled : false);
  /** The menu acts on all picked rows when it opens on one of them. */
  const ids = $derived<RowId[]>(!item ? [] : view.picked.includes(item.id) ? [...view.picked] : [item.id]);

  function remember(event: MouseEvent) {
    target = (event.target as Element).closest<HTMLElement>("[data-row]")?.dataset.row ?? null;
    // Between rows there is nothing to act on.
    if (!target) event.stopPropagation();
  }
</script>

{#snippet entry(icon: typeof PlayIcon, text: string, run: () => void, disabled = false)}
  <ContextMenu.Item {disabled} onclick={run}>
    <HugeiconsIcon {icon} />
    {text}
  </ContextMenu.Item>
{/snippet}

<ContextMenu.Root>
  <ContextMenu.Trigger>
    {#snippet child({ props })}
      <div {...props} class="flex min-h-full flex-col">
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div oncontextmenu={remember} class="flex flex-1 flex-col">{@render children()}</div>
      </div>
    {/snippet}
  </ContextMenu.Trigger>
  <ContextMenu.Content>
    {#if item}
      {#if ids.length === 1}
        {@render entry(PencilEdit02Icon, "Edit", () => {
          view.stopPicking();
          view.panel = { kind: item.list === "rules" ? "edit" : "open", id: item.id };
        })}
      {/if}
      {#if on}
        {@render entry(PauseIcon, "Turn off", () => void view.turn(ids, false))}
      {:else}
        {@render entry(PlayIcon, "Turn on", () => void view.turn(ids, true))}
      {/if}
      {#if item.list === "rules"}
        {@render entry(ArrowUpBigIcon, "Move to the top", () => void view.toTop(ids), ids.length === 1 && view.items[0]?.id === item.id)}
      {/if}
      {#if !view.picking}
        {@render entry(CheckmarkSquare02Icon, "Select", () => view.startPicking(item.id))}
      {/if}
      <ContextMenu.Separator />
      <ContextMenu.Item variant="destructive" onclick={() => void view.delete(ids)}>
        <HugeiconsIcon icon={Delete02Icon} />
        {ids.length === 1 ? "Delete" : `Delete ${ids.length}`}
      </ContextMenu.Item>
    {/if}
  </ContextMenu.Content>
</ContextMenu.Root>
