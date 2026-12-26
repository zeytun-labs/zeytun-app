<script lang="ts" generics="T extends { id: RowId; name: string }">
  // The list behind the tabs of Rules and DNS. Long lists keep only the rows around the
  // visible part in the page: hundreds of rows made the page slow to open.
  import { slidingRows } from "$lib/actions/sliding-highlight";
  import type { Snippet } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { DragDropVerticalIcon } from "@hugeicons/core-free-icons";
  import { DragDropProvider } from "@dnd-kit-svelte/svelte";
  import { useSortable } from "@dnd-kit-svelte/svelte/sortable";
  import { move } from "@dnd-kit/helpers";
  import { RestrictToVerticalAxis } from "@dnd-kit/abstract/modifiers";
  // @ts-expect-error resolved via vite alias to the @dnd-kit-svelte's dom instance
  import { defaultPreset, Feedback } from "@dnd-kit/dom";
  import Mark from "$lib/components/servers/mark.svelte";
  import { rowWindow } from "$lib/utils/row-window";
  import type { RowId, RowPicking } from "$lib/composables/row-picking.svelte";

  let {
    view,
    items,
    rowHeight,
    label,
    selected,
    movable,
    numbered = false,
    isOff,
    icon,
    detail,
    end,
  }: {
    view: RowPicking & {
      items: { id: RowId }[];
      /** A row that stands out without being open. */
      answer?: RowId | null;
      reorder?: (ids: RowId[]) => unknown;
    };
    items: T[];
    rowHeight: number;
    label: string;
    selected: RowId | null;
    /** Off while only a part of the list shows. */
    movable: boolean;
    /** Show the place in the whole list. */
    numbered?: boolean;
    isOff: (item: T) => boolean;
    icon: Snippet<[T]>;
    detail: Snippet<[T]>;
    end: Snippet<[T]>;
  } = $props();

  // The drop animation measures rows our own update has already moved.
  const plugins = [
    ...defaultPreset.plugins.filter((plugin: unknown) => plugin !== Feedback),
    Feedback.configure({ dropAnimation: null }),
  ];

  const ids = $derived(items.map((item) => item.id));
  const places = $derived(new Map(numbered ? view.items.map((item, i) => [item.id, i + 1]) : []));
  const picked = $derived(new Set(view.picked));

  let list = $state<HTMLElement | null>(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(typeof window === "undefined" ? 800 : window.innerHeight);
  // Sorting works between rows that exist, so a drag needs all of them.
  let allMounted = $state(false);
  const range = $derived(
    allMounted
      ? { start: 0, end: items.length }
      : rowWindow({ total: items.length, rowHeight, scrollTop, viewportHeight, overscan: 8 }),
  );

  const scroller = () => list?.closest<HTMLElement>("[data-scroll]") ?? null;

  $effect(() => {
    const viewport = scroller();
    if (!list || !viewport) return;
    const el = list;
    const measure = () => {
      scrollTop = viewport.getBoundingClientRect().top - el.getBoundingClientRect().top;
    };
    const observer = new ResizeObserver(() => {
      if (viewport.clientHeight > 0) viewportHeight = viewport.clientHeight;
      measure();
    });
    observer.observe(viewport);
    viewport.addEventListener("scroll", measure, { passive: true });
    return () => {
      observer.disconnect();
      viewport.removeEventListener("scroll", measure);
    };
  });

  // Bring a row into view when it was opened from somewhere else.
  const wanted = $derived(selected ?? view.answer ?? null);
  $effect(() => {
    const viewport = scroller();
    const at = wanted === null ? -1 : ids.indexOf(wanted);
    if (!list || !viewport || at < 0) return;
    const offset = list.getBoundingClientRect().top - viewport.getBoundingClientRect().top;
    const top = offset + at * rowHeight;
    if (top < 0 || top + rowHeight > viewport.clientHeight) {
      viewport.scrollTop += top - viewport.clientHeight / 2 + rowHeight / 2;
    }
  });

  function beforeDrag(event: Event) {
    if (event instanceof KeyboardEvent && event.key !== "Enter" && event.key !== " ") return;
    if ((event.target as Element).closest("[data-handle]")) allMounted = true;
  }
</script>

{#snippet row(item: T, index: number)}
  {@const { ref, handleRef, isDragging } = useSortable({
    id: item.id,
    index: () => index,
    disabled: () => !movable || view.picking,
  })}
  {@const isPicked = picked.has(item.id)}
  {@const isOpen = !view.picking && selected === item.id}
  {@const isAnswer = view.answer === item.id}
  {@const off = isOff(item)}
  <div
    {@attach ref}
    role="listitem"
    data-row={item.id}
    data-item
    data-active={isOpen || undefined}
    style:height="{rowHeight}px"
    class="group relative flex items-center rounded-2xl pe-3 {isDragging.current
      ? 'bg-muted z-10'
      : isPicked
        ? 'bg-primary-tint'
        : isAnswer && !isOpen
          ? 'bg-primary-tint ring-primary/50 ring-1 ring-inset'
          : ''}"
  >
    <span
      class="relative flex shrink-0 items-center justify-center {numbered || movable || view.picking ? 'w-10' : 'w-3'}"
    >
      {#if view.picking}
        <Mark on={isPicked} />
      {:else}
        {#if numbered}
          <span
            class="text-muted-foreground text-xs tabular-nums {movable
              ? isOpen
                ? 'opacity-0'
                : 'group-focus-within:opacity-0 group-hover:opacity-0'
              : ''}"
          >
            {places.get(item.id)}
          </span>
        {/if}
        {#if movable}
          <button
            type="button"
            data-handle
            {@attach handleRef}
            aria-label="Move {item.name}"
            class="text-muted-foreground hover:text-foreground focus-visible:ring-ring absolute cursor-grab rounded p-1 outline-none group-hover:opacity-100 focus-visible:opacity-100 focus-visible:ring-2 {isOpen
              ? ''
              : 'opacity-0'}"
          >
            <HugeiconsIcon icon={DragDropVerticalIcon} class="size-4" />
          </button>
        {/if}
      {/if}
    </span>
    <button
      type="button"
      aria-current={isOpen ? "true" : undefined}
      aria-pressed={view.picking ? isPicked : undefined}
      onclick={(event) => view.click(item.id, event, ids)}
      class="focus-visible:ring-ring flex h-full min-w-0 flex-1 items-center gap-3 rounded-2xl text-start outline-none select-none focus-visible:ring-2 focus-visible:ring-inset {off
        ? 'opacity-50'
        : ''}"
    >
      {@render icon(item)}
      {@render detail(item)}
      {#if off}<span class="text-muted-foreground shrink-0 text-xs">Off</span>{/if}
      <span class="flex max-w-[45%] shrink-0 items-center gap-2 text-[13px]">{@render end(item)}</span>
    </button>
  </div>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  bind:this={list}
  use:slidingRows
  role="list"
  aria-label={label}
  onpointerdowncapture={beforeDrag}
  onkeydowncapture={beforeDrag}
>
  <div aria-hidden="true" style:height="{range.start * rowHeight}px"></div>
  <DragDropProvider
    {plugins}
    modifiers={[
      // @ts-ignore the package's own types disagree
      RestrictToVerticalAxis,
    ]}
    onDragEnd={(event: any) => {
      if (event.canceled) return;
      const next = move(ids, event);
      if (next.some((id, i) => id !== ids[i])) void view.reorder?.(next);
    }}
  >
    {#each items.slice(range.start, range.end) as item, i (item.id)}
      {@render row(item, range.start + i)}
    {/each}
  </DragDropProvider>
  <div aria-hidden="true" style:height="{(items.length - range.end) * rowHeight}px"></div>
</div>
