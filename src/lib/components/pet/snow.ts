// The snow on top of the box under the power button. It is a heightmap: one
// column every few pixels, each holding how deep the snow is there. It starts
// bare and snows in over a few seconds; it can be scooped up into snowballs,
// a snowball slammed into it leaves a hill, it slides down when piled too
// steep, and it slowly snows back to its usual depth. Pure, so it can be
// tested without a browser.

export const COLUMN = 3;
/** How fast it snows in, in pixels of depth per second (bare to full in ~12s). */
export const FILL_RATE = 1.1;
/** Steepest slope (depth difference between neighbours) before it slides. */
const REPOSE = 1.6;
const GRAVITY = 900;
const FLAKE_VOLUME = 0.9;
/** Snow falling on the box piles up only this far above its usual depth. */
export const DRIFT = 5;
/** No hill gets deeper than this, however much is slammed into it. */
export const MAX_DEPTH = 34;

export interface Flake {
  x: number;
  /** Height above the baseline. */
  y: number;
  vx: number;
  vy: number;
  size: number;
  /** Fell off the end of the box: keeps falling and fades. */
  spilled: boolean;
  age: number;
}

/** The usual depth: a soft band with gentle rolls, like snow on a ledge. */
export function usualDepth(x: number): number {
  return Math.max(7, 10 + 2.4 * Math.sin(x / 57 + 1.3) + 1.6 * Math.sin(x / 21 + 0.4) + 0.9 * Math.sin(x / 9.7 + 2));
}

const columns = (width: number) => Math.max(2, Math.ceil(width / COLUMN) + 1);

/** Thinner toward the ends, where the box's corners curve away under it. */
export function usualFor(width: number): Float32Array {
  return Float32Array.from({ length: columns(width) }, (_, i) => {
    const x = Math.min(width, i * COLUMN);
    const edge = Math.min(x, width - x);
    const taper = edge >= 16 ? 1 : 0.25 + 0.75 * Math.sin(((edge / 16) * Math.PI) / 2);
    return usualDepth(x) * taper;
  });
}

export class SnowField {
  width: number;
  depths: Float32Array;
  usual: Float32Array;
  flakes: Flake[] = [];

  constructor(width: number, full = false) {
    this.width = width;
    this.usual = usualFor(width);
    this.depths = full ? this.usual.slice() : new Float32Array(this.usual.length);
  }

  /** The box changed width: keep the snow, stretched to fit. */
  resize(width: number) {
    if (width === this.width) return;
    const old = this.depths;
    const scale = (old.length - 1) / Math.max(1, columns(width) - 1);
    this.width = width;
    this.usual = usualFor(width);
    this.depths = Float32Array.from({ length: this.usual.length }, (_, i) => {
      const at = i * scale;
      const a = Math.floor(at);
      const b = Math.min(old.length - 1, a + 1);
      return old[a] + (old[b] - old[a]) * (at - a);
    });
  }

  get volume(): number {
    return this.depths.reduce((sum, depth) => sum + depth, 0) * COLUMN;
  }

  /** Depth of snow at a point, between columns. */
  depthAt(x: number): number {
    const at = Math.max(0, Math.min(this.depths.length - 1, x / COLUMN));
    const i = Math.floor(at);
    const j = Math.min(this.depths.length - 1, i + 1);
    return this.depths[i] + (this.depths[j] - this.depths[i]) * (at - i);
  }

  /** Average depth over a stretch, for something sitting on it. */
  levelUnder(from: number, to: number): number {
    let sum = 0;
    let n = 0;
    for (let x = from; x <= to; x += COLUMN) {
      sum += this.depthAt(x);
      n++;
    }
    return n ? sum / n : 0;
  }

  #column(x: number) {
    return Math.round(x / COLUMN);
  }

  /** Adds snow (area, in px²) around a point. Off the ends, it spills. */
  add(x: number, amount: number, fromY = 0) {
    const i = this.#column(x);
    if (i < 0 || i >= this.depths.length) return this.#spill(i < 0 ? -1 : 1, amount, fromY);
    this.depths[i] = Math.min(MAX_DEPTH, this.depths[i] + amount / COLUMN);
  }

  /**
   * Falling snow landing: it fills the snow up to a little above its usual
   * depth and no further, so leaving Home open all day doesn't bury the box.
   */
  dust(x: number, amount: number) {
    const i = this.#column(x);
    if (i < 0 || i >= this.depths.length) return;
    const room = this.usual[i] + DRIFT - this.depths[i];
    if (room > 0) this.depths[i] += Math.min(room, amount / COLUMN);
  }

  /** The deepest point, for how tall the area you can grab the snow in is. */
  get peak(): number {
    return this.depths.reduce((top, depth) => Math.max(top, depth), 0);
  }

  #spill(side: -1 | 1, amount: number, fromY: number) {
    for (let left = amount; left > 0; left -= FLAKE_VOLUME * COLUMN * 2) {
      this.flakes.push({
        x: side < 0 ? -Math.random() * 3 : this.width + Math.random() * 3,
        y: fromY,
        vx: side * (40 + Math.random() * 60),
        vy: -Math.random() * 40,
        size: 2 + Math.round(Math.random()),
        spilled: true,
        age: 0,
      });
    }
  }

  /**
   * Scoops snow from under something `radius` wide, up to `amount` px².
   * Returns how much it got; a snowball grows by that.
   */
  collect(x: number, radius: number, amount: number): number {
    const from = Math.max(0, this.#column(x - radius));
    const to = Math.min(this.depths.length - 1, this.#column(x + radius));
    let available = 0;
    for (let i = from; i <= to; i++) available += this.depths[i];
    if (available <= 0) return 0;
    const share = Math.min(1, amount / (available * COLUMN));
    let taken = 0;
    for (let i = from; i <= to; i++) {
      const take = this.depths[i] * share;
      this.depths[i] -= take;
      taken += take * COLUMN;
    }
    return taken;
  }

  /** A snowball slammed down: its snow piles up into a hill where it hit. */
  mound(x: number, amount: number, radius: number) {
    const sigma = Math.max(COLUMN, radius * 0.9);
    const reach = Math.ceil((sigma * 2.5) / COLUMN);
    const centre = this.#column(x);
    const weights: [number, number][] = [];
    let total = 0;
    for (let i = centre - reach; i <= centre + reach; i++) {
      const w = Math.exp(-(((i - centre) * COLUMN) ** 2) / (2 * sigma * sigma));
      weights.push([i, w]);
      total += w;
    }
    for (const [i, w] of weights) this.add(i * COLUMN, (amount * w) / total, 10);
  }

  /** Pushes snow sideways, piling it just ahead. */
  push(x: number, dx: number, strength = 1) {
    if (!dx) return;
    const radius = 9;
    const dir = Math.sign(dx);
    const share = Math.min(1, (Math.abs(dx) / radius) * strength);
    const centre = this.#column(x);
    const reach = Math.ceil(radius / COLUMN);
    let carried = 0;
    for (let i = centre - reach; i <= centre + reach; i++) {
      if (i < 0 || i >= this.depths.length) continue;
      const take = this.depths[i] * share * (1 - Math.abs(i - centre) / (reach + 1));
      this.depths[i] -= take;
      carried += take * COLUMN;
    }
    const ahead = (centre + dir * (reach + 1)) * COLUMN;
    this.add(ahead, carried * 0.5, 8);
    this.add(ahead + dir * COLUMN, carried * 0.3, 8);
    this.add(ahead + dir * COLUMN * 2, carried * 0.2, 8);
  }

  /** Throws a little snow up into the air; it lands back on the snow. */
  puff(x: number, strength = 1) {
    const taken = this.collect(x, 5, 14 * strength);
    const count = Math.round(taken / (FLAKE_VOLUME * COLUMN));
    for (let n = 0; n < count; n++) {
      this.flakes.push({
        x: x + (Math.random() - 0.5) * 8,
        y: this.depthAt(x),
        vx: (Math.random() - 0.5) * 160 * strength,
        vy: (120 + Math.random() * 160) * strength,
        size: 2 + Math.round(Math.random()),
        spilled: false,
        age: 0,
      });
    }
  }

  /** Jets blowing down: snow is pushed out to both sides and some flies up. */
  blow(x: number, strength = 1) {
    this.push(x - 2, -6 * strength, 0.6);
    this.push(x + 2, 6 * strength, 0.6);
    if (Math.random() < 0.5 * strength) this.puff(x, 0.5 * strength);
  }

  /** Snows in toward the usual depth. Returns whether any is still missing. */
  grow(dt: number): boolean {
    let missing = false;
    for (let i = 0; i < this.depths.length; i++) {
      const gap = this.usual[i] - this.depths[i];
      if (gap <= 0.01) continue;
      this.depths[i] += Math.min(gap, FILL_RATE * dt);
      missing = true;
    }
    return missing;
  }

  /** One step. Returns whether anything is still moving. */
  step(dt: number, snowing = true): boolean {
    let moving = this.#slide();

    const kept: Flake[] = [];
    for (const flake of this.flakes) {
      flake.age += dt;
      flake.vy -= GRAVITY * dt;
      flake.x += flake.vx * dt;
      flake.y += flake.vy * dt;
      flake.vx *= 1 - 1.5 * dt;
      if (!flake.spilled && (flake.x < 0 || flake.x > this.width)) flake.spilled = true;
      if (flake.spilled) {
        if (flake.y > -140 && flake.age < 1.6) kept.push(flake);
      } else if (flake.vy < 0 && flake.y <= this.depthAt(flake.x)) {
        this.add(flake.x, FLAKE_VOLUME * COLUMN);
      } else {
        kept.push(flake);
      }
    }
    this.flakes = kept;
    if (kept.length) moving = true;
    if (snowing && this.grow(dt)) moving = true;
    return moving;
  }

  #slide(): boolean {
    let moved = false;
    const d = this.depths;
    for (let pass = 0; pass < 2; pass++) {
      for (let i = 0; i < d.length - 1; i++) {
        const diff = d[i] - d[i + 1];
        if (Math.abs(diff) <= REPOSE) continue;
        const flow = (Math.abs(diff) - REPOSE) * 0.25;
        d[i] -= Math.sign(diff) * flow;
        d[i + 1] += Math.sign(diff) * flow;
        if (flow > 0.02) moved = true;
      }
    }
    return moved;
  }
}
