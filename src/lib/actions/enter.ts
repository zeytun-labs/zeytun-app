import { prefersReducedMotion } from "svelte/motion";

export type EnterOptions = {
  /** Plays again when this changes, without building the content again. */
  key?: unknown;
  /** Place of the shown tab; content then comes from the side it is on. */
  at?: number;
  /** How far it comes from below, when there is no side. */
  y?: number;
  delay?: number;
};

/** New content settles into place instead of just being there. */
export function enter(node: HTMLElement, options: EnterOptions = {}) {
  let { key, at } = options;

  function play(x: number, { y = 8, delay = 0 }: EnterOptions) {
    if (prefersReducedMotion.current) return;
    node.animate(
      [
        { opacity: 0, transform: x ? `translateX(${x}px)` : `translateY(${y}px)` },
        { opacity: 1, transform: "none" },
      ],
      { duration: 260, delay, easing: "cubic-bezier(0.22, 1, 0.36, 1)", fill: "backwards" },
    );
  }
  play(0, options);

  return {
    update(next: EnterOptions) {
      if (next.key === key && next.at === at) return;
      const side = at !== undefined && next.at !== undefined ? Math.sign(next.at - at) : 0;
      ({ key, at } = next);
      play(side * 20, next);
    },
  };
}
