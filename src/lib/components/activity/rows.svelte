<script lang="ts" generics="T">
  // A long list that changes every second. Only the rows around the visible
  // part are in the page, and what you are reading stays in its place when
  // new rows arrive above it.
  import { prefersReducedMotion } from "svelte/motion";
  import { flip } from "svelte/animate";
  import { SLIDE_MS, slidingRows } from "$lib/actions/sliding-highlight";
  import type { Snippet } from "svelte";
  import { rowWindow } from "$lib/utils/row-window";

  let {
    items,
    id,
    rowHeight,
    label,
    selected,
    onselect,
    row,
  }: {
    items: T[];
    id: (item: T) => string;
    rowHeight: number;
    label: string;
    selected: string | null;
    onselect: (id: string) => void;
    row: Snippet<[T]>;
  } = $props();

  let list = $state<HTMLElement | null>(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(typeof window === "undefined" ? 800 : window.innerHeight);
  const range = $derived(
    rowWindow({ total: items.length, rowHeight, scrollTop, viewportHeight, overscan: 6 }),
  );

  const scroller = () => list?.closest<HTMLElement>("[data-scroll]") ?? null;

  /** The row at the top edge, once the list is scrolled. */
  let topRow: string | null = null;

  $effect(() => {
    const viewport = scroller();
    if (!list || !viewport) return;
    const el = list;
    const measure = () => {
      scrollTop = viewport.getBoundingClientRect().top - el.getBoundingClientRect().top;
      const at = items[Math.floor(scrollTop / rowHeight)];
      topRow = scrollTop > 0 && at ? id(at) : null;
    };
    const observer = new ResizeObserver(() => {
      if (viewport.clientHeight > 0) viewportHeight = viewport.clientHeight;
    });
    observer.observe(viewport);
    viewport.addEventListener("scroll", measure, { passive: true });
    return () => {
      observer.disconnect();
      viewport.removeEventListener("scroll", measure);
    };
  });

  $effect(() => {
    const rows = items;
    const viewport = scroller();
    if (!viewport || topRow === null) return;
    const at = rows.findIndex((item) => id(item) === topRow);
    if (at < 0) return;
    const top = viewport.getBoundingClientRect().top - (list?.getBoundingClientRect().top ?? 0);
    const moved = at - Math.floor(top / rowHeight);
    if (moved !== 0) viewport.scrollTop += moved * rowHeight;
  });

  // At the top of the list rows move over for new ones. Further down the list
  // keeps its place instead, so there is nothing to see.
  const travels = $derived(scrollTop <= 0 && !prefersReducedMotion.current);

  /** Everything the list had a moment ago, on screen or not. */
  let known: Set<string> | null = null;
  $effect(() => {
    const ids = new Set(items.map(id));
    // Rows of this update have to compare with the one before it.
    const timer = setTimeout(() => (known = ids));
    return () => clearTimeout(timer);
  });
  /** A row that is really new slides in; one that scrolled into view does not. */
  const arrive = (key: string) => (node: HTMLElement) => {
    if (!known || known.has(key) || prefersReducedMotion.current) return;
    node.animate([{ opacity: 0, transform: "translateX(-14px)" }, { opacity: 1, transform: "none" }], {
      duration: 320,
      easing: "cubic-bezier(0.22, 1, 0.36, 1)",
    });
  };

  function handleKey(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || event.metaKey || event.ctrlKey || event.altKey) return;
    const at = items.findIndex((item) => id(item) === selected);
    const next = items[at + step];
    if (!next) return;
    event.preventDefault();
    onselect(id(next));
    // The next row may still have to be drawn.
    requestAnimationFrame(() => {
      const target = list?.querySelector<HTMLElement>(`[data-row="${CSS.escape(id(next))}"]`);
      target?.focus({ preventScroll: true });
      target?.scrollIntoView({ block: "nearest" });
    });
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div bind:this={list} use:slidingRows role="list" aria-label={label} onkeydown={handleKey}>
  <div aria-hidden="true" style:height="{range.start * rowHeight}px"></div>
  {#each items.slice(range.start, range.end) as item (id(item))}
    {@const key = id(item)}
    <div animate:flip={{ duration: travels ? SLIDE_MS : 0 }} role="listitem" style:height="{rowHeight}px">
      <button
        type="button"
        data-row={key}
        aria-current={selected === key ? "true" : undefined}
        onclick={() => onselect(key)}
        class="focus-visible:ring-ring flex h-full w-full items-center gap-3 rounded-2xl px-3 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
        data-item
        data-active={selected === key || undefined}
        {@attach arrive(key)}
      >
        {@render row(item)}
      </button>
    </div>
  {/each}
  <div aria-hidden="true" style:height="{(items.length - range.end) * rowHeight}px"></div>
</div>
