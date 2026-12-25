<script lang="ts">
  // Servers whose order matters: a path through several of them ("row"), or
  // which one to try first ("failover").
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Cancel01Icon,
    DragDropVerticalIcon,
    GlobeIcon,
    Touch01Icon,
  } from "@hugeicons/core-free-icons";
  import { DragDropProvider } from "@dnd-kit-svelte/svelte";
  import { useSortable } from "@dnd-kit-svelte/svelte/sortable";
  import { move } from "@dnd-kit/helpers";
  import { RestrictToVerticalAxis } from "@dnd-kit/abstract/modifiers";
  import { splitFlag } from "$lib/core/server-view";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Flag from "./flag.svelte";
  import { WELL } from "./look";

  let {
    tags,
    path = false,
    current = null,
    onchange,
  }: {
    tags: string[];
    /** Show it as a path from you to the website. */
    path?: boolean;
    /** The one in use now, if known. */
    current?: string | null;
    /** Without it the order only shows. */
    onchange?: (tags: string[]) => void;
  } = $props();

  const label = (tag: string) => splitFlag(profileStore.getMemberName(tag));

  function hint(i: number): string {
    if (!path) {
      if (tags[i] === current) return "In use now";
      return i === 0 ? "Used first" : `Backup ${i}`;
    }
    if (tags.length === 1) return "Add one more server";
    if (i === 0) return "Sees you, not the website";
    if (i === tags.length - 1) return "Sees the website, not you";
    return "Sees neither you nor the website";
  }
</script>

{#snippet end(icon: typeof GlobeIcon, name: string, text: string)}
  <div class="flex h-13.5 items-center gap-3 px-3">
    <span class="bg-muted flex size-8 shrink-0 items-center justify-center rounded-[10px]">
      <HugeiconsIcon {icon} class="text-muted-foreground size-4.5" />
    </span>
    <div class="min-w-0 flex-1">
      <div class="truncate text-[13px]">{name}</div>
      <div class="text-muted-foreground truncate text-xs">{text}</div>
    </div>
  </div>
{/snippet}

{#snippet line()}
  <span aria-hidden="true" class="bg-primary ms-6.75 -my-1.5 block h-3 w-0.5 rounded-full"></span>
{/snippet}

{#snippet row(tag: string, i: number)}
  {@const { ref, handleRef, isDragging } = useSortable({
    id: tag,
    index: () => i,
    disabled: () => !onchange,
  })}
  {@const { flag, name } = label(tag)}
  <div
    {@attach ref}
    class="flex h-13.5 items-center gap-3 rounded-2xl px-3 {isDragging.current
      ? 'bg-muted relative z-10'
      : ''}"
  >
    <span class="flex w-8 shrink-0 justify-center">
      <Flag {flag} large={false} />
    </span>
    <div class="min-w-0 flex-1">
      <div class="truncate text-[13px]">{name}</div>
      <div class="text-muted-foreground truncate text-xs">{hint(i)}</div>
    </div>
    {#if onchange}
      <button
        type="button"
        aria-label="Move {name}"
        {@attach handleRef}
        class="text-muted-foreground hover:text-foreground focus-visible:ring-ring cursor-grab rounded p-1 outline-none focus-visible:ring-2"
      >
        <HugeiconsIcon icon={DragDropVerticalIcon} class="size-4" />
      </button>
      <button
        type="button"
        aria-label="Remove {name}"
        onclick={() => onchange(tags.filter((item) => item !== tag))}
        class="text-muted-foreground hover:text-foreground focus-visible:ring-ring rounded p-1 outline-none focus-visible:ring-2"
      >
        <HugeiconsIcon icon={Cancel01Icon} class="size-4" />
      </button>
    {/if}
  </div>
{/snippet}

<div class={WELL}>
  {#if path}
    {@render end(Touch01Icon, "You", "Your internet provider sees only the next step")}
    {@render line()}
  {/if}
  <DragDropProvider
    modifiers={[
      // @ts-ignore the package's own types disagree
      RestrictToVerticalAxis,
    ]}
    onDragEnd={(event: any) => onchange?.(move(tags, event))}
  >
    {#each tags as tag, i (tag)}
      {@render row(tag, i)}
      {#if path}{@render line()}{/if}
    {/each}
  </DragDropProvider>
  {#if path}
    {@render end(
      GlobeIcon,
      "Website",
      tags.length ? `Sees ${label(tags[tags.length - 1]).name}` : "Pick the servers in between",
    )}
  {/if}
</div>
