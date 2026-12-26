// The winter scene outlives the Home page: leave and come back, and the snow
// and snowballs are where they were. It starts bare when Zeytun opens.

import { SnowField } from "./snow";
import type { Ball } from "./snowballs";

export interface Burst {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  age: number;
  powder: boolean;
}

export const winter = {
  field: null as SnowField | null,
  balls: [] as Ball[],
  /** Bits of a snowball that broke, flying in the window. */
  bursts: [] as Burst[],
  nextBall: 1,
  /** The top edge of the box the snow lies on, for the falling flakes. */
  anchor: null as HTMLElement | null,
};

export function fieldFor(width: number, full: boolean): SnowField {
  if (!winter.field) winter.field = new SnowField(width, full);
  else winter.field.resize(width);
  return winter.field;
}

/**
 * Breaks into bits that fly out and fall; "powder" is finer and drifts away,
 * for a snowball that hit the edge of the window.
 */
export function burst(x: number, y: number, size: number, powder = false) {
  const count = Math.min(powder ? 40 : 26, (powder ? 14 : 6) + Math.round(size * (powder ? 1.4 : 1)));
  for (let i = 0; i < count; i++) {
    const a = Math.random() * Math.PI * 2;
    const speed = (powder ? 30 : 60) + Math.random() * (powder ? 120 : 220);
    winter.bursts.push({
      x: x + (Math.random() - 0.5) * size,
      y: y + (Math.random() - 0.5) * size,
      vx: Math.cos(a) * speed,
      vy: Math.sin(a) * speed - (powder ? 40 : 120),
      size: powder ? 1 + Math.random() * 2 : 2 + Math.random() * 2,
      age: 0,
      powder,
    });
  }
}
