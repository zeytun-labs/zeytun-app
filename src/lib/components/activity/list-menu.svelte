<script lang="ts">
  // One menu for the whole list: a menu per row would make a long list slow.
  import type { Snippet } from "svelte";
  import * as ContextMenu from "$lib/components/ui/context-menu";

  let { children, menu }: { children: Snippet; menu: Snippet<[string]> } = $props();

  let target = $state<string | null>(null);

  function remember(event: MouseEvent) {
    target = (event.target as Element).closest<HTMLElement>("[data-row]")?.dataset.row ?? null;
    // Between rows there is nothing to act on.
    if (!target) event.stopPropagation();
  }
</script>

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
    {#if target}{@render menu(target)}{/if}
  </ContextMenu.Content>
</ContextMenu.Root>
