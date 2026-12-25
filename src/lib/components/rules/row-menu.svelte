<script lang="ts">
  // One menu for the whole list: a menu per row would make a long list slow.
  import type { Snippet } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ArrowUpBigIcon,
    CheckmarkSquare02Icon,
    Delete02Icon,
    PauseIcon,
    PencilEdit02Icon,
    PinIcon,
    PlayIcon,
  } from "@hugeicons/core-free-icons";
  import * as ContextMenu from "$lib/components/ui/context-menu";
  import { rulesView as view, type RowId } from "./view.svelte";

  let { children }: { children: Snippet } = $props();

  let target = $state<string | null>(null);
  const item = $derived(view.items.find((row) => String(row.id) === target));
  const on = $derived(item ? (item.list === "rulesets" ? item.set : item.rule).enabled !== false : false);
  /** The menu acts on all picked rows when it opens on one of them. */
  const ids = $derived<RowId[]>(!item ? [] : view.picked.includes(item.id) ? [...view.picked] : [item.id]);
  const single = $derived(ids.length === 1);

  function remember(event: MouseEvent) {
    target = (event.target as Element).closest<HTMLElement>("[data-row]")?.dataset.row ?? null;
    // Between rows there is nothing to act on.
    if (!target) event.stopPropagation();
  }
</script>

{#snippet entry(icon: typeof PinIcon, text: string, run: () => void, disabled = false)}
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
      {#if single}
        {@render entry(PencilEdit02Icon, "Edit", () => {
          view.stopPicking();
          view.panel = { kind: "edit", id: item.id };
        })}
      {/if}
      {@render entry(on ? PauseIcon : PlayIcon, on ? "Turn off" : "Turn on", () => void view.change(ids, { enabled: !on }))}
      {@render entry(ArrowUpBigIcon, "Move to the top", () => void view.toTop(ids), single && view.items[0]?.id === item.id)}
      {#if item.list === "temp" && single}
        {@render entry(PinIcon, "Keep it always", () => void view.keepAlways(item.rule))}
      {/if}
      {#if !view.picking}
        {@render entry(CheckmarkSquare02Icon, "Select", () => view.startPicking(item.id))}
      {/if}
      <ContextMenu.Separator />
      <ContextMenu.Item variant="destructive" onclick={() => void view.delete(ids)}>
        <HugeiconsIcon icon={Delete02Icon} />
        {single ? "Delete" : `Delete ${ids.length}`}
      </ContextMenu.Item>
    {/if}
  </ContextMenu.Content>
</ContextMenu.Root>
