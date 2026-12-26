/**
 * The marks behind items that slide from one item to the next: a faint one
 * that follows the pointer, and one that rests on the chosen item.
 *
 * Menus and selects use a single mark for both. Tabs, lists and choosers pass
 * `active` and get two.
 */
const MENU_ITEMS = [
  '[data-slot$="-item"]',
  '[data-slot$="-trigger"]',
  '[role="menuitem"]',
  '[role="menuitemcheckbox"]',
  '[role="menuitemradio"]',
  '[role="option"]',
].join(",");

/** Chosen: bits-ui's own state, or `data-active` on our own items. */
const CHOSEN = ['[data-state="active"]', '[data-active]:not([data-active="false"])'];

/** Rows that change places (`animate:flip`) use the same, so both stay together. */
export const SLIDE_MS = 220;
const SLIDE_EASING = "cubic-bezier(0.33, 1, 0.68, 1)";

export type SlidingOptions = {
  /** Look of the mark on the chosen item. Without it one mark does both. */
  active?: string;
  /** Look of the mark under the pointer. */
  hover?: string;
  /** Corner radius class. */
  radius?: string;
  /** What counts as an item. */
  items?: string;
  /**
   * Paint behind plain, unpositioned content. Off for menus and tabs, whose
   * items are positioned and paint above the mark by themselves.
   */
  behind?: boolean;
};

export function slidingHighlight(node: HTMLElement, options: SlidingOptions = {}) {
  const items = options.items ?? MENU_ITEMS;
  const chosen = items
    .split(",")
    .flatMap((item) => CHOSEN.map((state) => item + state))
    .join(",");
  const withState = (state: string) =>
    items
      .split(",")
      .map((item) => item + state)
      .join(",");

  if (getComputedStyle(node).position === "static") node.style.position = "relative";
  if (options.behind) node.style.isolation = "isolate";

  const reduced = matchMedia("(prefers-reduced-motion: reduce)");

  /** Layout position inside `node`. Not getBoundingClientRect: menus are scaled while they open. */
  function offsetOf(el: HTMLElement) {
    let left = 0;
    let top = 0;
    let at: HTMLElement | null = el;
    while (at && at !== node) {
      left += at.offsetLeft;
      top += at.offsetTop;
      at = at.offsetParent as HTMLElement | null;
    }
    return { left, top };
  }

  /** True while a row travels to a new place; the mark then goes along. */
  const isTravelling = (el: HTMLElement) =>
    [el, el.parentElement].some((part) =>
      part?.getAnimations().some((animation) => !(animation instanceof CSSTransition) && !(animation instanceof CSSAnimation)),
    );

  function makeMark(look: string, isActive: boolean) {
    const mark = document.createElement("div");
    mark.setAttribute("aria-hidden", "true");
    mark.dataset.slidingMark = "";
    mark.className = `pointer-events-none absolute top-0 left-0 ${options.behind ? "-z-1" : "z-0"} ${options.radius ?? "rounded-2xl"} ${look}`;
    mark.style.opacity = "0";
    let target: HTMLElement | null = null;
    let shown = false;
    let box = "";
    let slidesUntil = 0;

    /** `el` null hides it where it is. */
    function place(el: HTMLElement | null) {
      if (!mark.isConnected) node.prepend(mark);
      if (!el || !el.offsetWidth) {
        target = null;
        if (shown) {
          mark.style.transition = "opacity 150ms ease-out";
          mark.style.opacity = "0";
          shown = false;
        }
        return;
      }
      const { left, top } = offsetOf(el);
      const next = `${left},${top},${el.offsetWidth},${el.offsetHeight}`;
      if (shown && el === target && next === box) return;
      // Slide only from item to item. Showing up, or an item that was moved
      // or resized by the page, must not leave the mark trailing behind.
      // An item that still grows when the mark is on its way is followed too.
      const now = performance.now();
      const leaves = shown && !reduced.matches && (el !== target || isTravelling(el));
      if (leaves) slidesUntil = now + SLIDE_MS;
      const slides = leaves || now < slidesUntil;
      const move = slides
        ? ["transform", "width", "height"].map((name) => `${name} ${SLIDE_MS}ms ${SLIDE_EASING}`).join(", ") + ", "
        : "";
      mark.style.transition = `${move}opacity 150ms ease-out`;
      mark.style.transform = `translate(${left}px, ${top}px)`;
      mark.style.width = `${el.offsetWidth}px`;
      mark.style.height = `${el.offsetHeight}px`;
      mark.style.opacity = "1";
      target = el;
      shown = true;
      box = next;
      if (isActive && !el.hasAttribute("data-blob-on")) {
        clearOn();
        // For text that needs another color on the mark.
        el.setAttribute("data-blob-on", "");
      }
    }

    node.prepend(mark);
    return { mark, place };
  }

  const clearOn = () =>
    node.querySelectorAll("[data-blob-on]").forEach((el) => el.removeAttribute("data-blob-on"));

  const active = options.active ? makeMark(options.active, true) : null;
  // Prepended last, so it paints below the active one.
  const hover = makeMark(options.hover ?? "bg-foreground/10", false);

  let pointer: { x: number; y: number } | null = null;
  let frame = 0;
  let later: ReturnType<typeof setTimeout> | undefined;

  const itemAt = (target: EventTarget | null) => {
    const item = target instanceof Element ? target.closest<HTMLElement>(items) : null;
    return item && node.contains(item) ? item : null;
  };
  const chosenItem = () => node.querySelector<HTMLElement>(chosen);

  /** Put both marks where they belong now. */
  function sync() {
    frame = 0;
    const rest = chosenItem();
    active?.place(rest);
    if (active && !rest) clearOn();

    const pointed = pointer ? itemAt(document.elementFromPoint(pointer.x, pointer.y)) : null;
    const wanted =
      pointed ??
      node.querySelector<HTMLElement>(`${withState("[data-highlighted]")},${withState("[data-selected]")}`) ??
      node.querySelector<HTMLElement>(withState(":focus-visible")) ??
      (active ? null : rest);
    const usable = wanted && !wanted.matches(':disabled, [aria-disabled="true"], [data-disabled]');
    // The chosen one already stands out.
    hover.place(usable && !(active && wanted.matches(chosen)) ? wanted : null);
  }
  const schedule = () => (frame ||= requestAnimationFrame(sync));

  function onPointer(event: PointerEvent) {
    if (event.pointerType === "touch") return;
    pointer = { x: event.clientX, y: event.clientY };
    schedule();
  }
  function onLeave() {
    pointer = null;
    schedule();
  }

  const observer = new MutationObserver((changes) => {
    if (changes.every((change) => [...change.addedNodes, ...change.removedNodes].some((el) => el === hover.mark || el === active?.mark))) return;
    schedule();
    // Rows may still be on their way under a pointer that stands still.
    if (pointer) {
      clearTimeout(later);
      later = setTimeout(schedule, SLIDE_MS + 40);
    }
  });
  observer.observe(node, {
    attributes: true,
    attributeFilter: ["data-highlighted", "data-selected", "data-state", "data-active", "disabled"],
    childList: true,
    subtree: true,
  });
  const sizes = new ResizeObserver(schedule);
  sizes.observe(node);

  node.addEventListener("pointerover", onPointer);
  node.addEventListener("pointermove", onPointer, { passive: true });
  node.addEventListener("pointerleave", onLeave);
  node.addEventListener("focusin", schedule);
  node.addEventListener("focusout", schedule);

  schedule();

  return {
    destroy() {
      observer.disconnect();
      sizes.disconnect();
      cancelAnimationFrame(frame);
      clearTimeout(later);
      node.removeEventListener("pointerover", onPointer);
      node.removeEventListener("pointermove", onPointer);
      node.removeEventListener("pointerleave", onLeave);
      node.removeEventListener("focusin", schedule);
      node.removeEventListener("focusout", schedule);
      clearOn();
      hover.mark.remove();
      active?.mark.remove();
    },
  };
}

const ITEM = "[data-item]";

/** For lists of rows: mark each row with `data-item`, the open one with `data-active`. */
export const slidingRows = (node: HTMLElement) =>
  slidingHighlight(node, { items: ITEM, active: "bg-muted", hover: "bg-muted/50", behind: true });

/** The same for choosers, where the chosen one is green. */
export const slidingChoices = (node: HTMLElement) =>
  slidingHighlight(node, { items: ITEM, active: "bg-primary-tint", hover: "bg-muted/60", behind: true });

/** Small round filters in one line. */
export const slidingChips = (node: HTMLElement) =>
  slidingHighlight(node, {
    items: ITEM,
    active: "bg-muted",
    hover: "bg-muted/50",
    radius: "rounded-full",
    behind: true,
  });

/** Round filters that look like tabs. */
export const slidingPills = (node: HTMLElement) =>
  slidingHighlight(node, {
    items: ITEM,
    active: "bg-primary",
    radius: "rounded-full",
    behind: true,
  });
