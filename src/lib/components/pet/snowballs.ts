// Snowballs: rolled up from the snow, picked up, thrown. Positions are in the
// window (client pixels), except a ball on the snow, which keeps its place
// along the snow so it moves with the box. Pure, so it can be tested.

export type BallState = "roll" | "snow" | "held" | "fly";

export interface Ball {
  id: number;
  state: BallState;
  /** Centre, in the window. */
  x: number;
  y: number;
  vx: number;
  vy: number;
  /** How much snow it holds (px²); its size follows from this. */
  volume: number;
  /** Turned as it rolls, in radians. */
  turn: number;
  /** Along the snow, while it rolls or rests on it. */
  along: number;
  /** Keeps its lumpy outline its own. */
  seed: number;
}

export const GRAVITY = 1900;
/** Coming down faster than this, it smashes into the snow and leaves a hill. */
export const SLAM_SPEED = 520;
const MAX_RADIUS = 22;

export function radiusOf(volume: number): number {
  return Math.min(MAX_RADIUS, Math.sqrt(Math.max(0, volume) / Math.PI) * 1.15);
}

export interface World {
  width: number;
  height: number;
  /** Top of the snow at a window x (window y), or null where there is none. */
  snowTop: (x: number) => number | null;
}

/** "poof": hit the edge of the window and turned to powder. */
export type Landing = "none" | "snow" | "slam" | "poof";

/** One step of a ball in flight. */
export function stepBall(ball: Ball, dt: number, world: World): Landing {
  const r = radiusOf(ball.volume);
  if (ball.state !== "fly") return "none";

  const before = ball.y;
  ball.vy += GRAVITY * dt;
  ball.vx *= 1 - 0.2 * dt;
  ball.x += ball.vx * dt;
  ball.y += ball.vy * dt;
  ball.turn += (ball.vx * dt) / Math.max(1, r);

  if (ball.vy > 0) {
    const top = world.snowTop(ball.x);
    // Reached the snow on the way down. Let go a little below its surface
    // (pressed into it) counts too; only well below is past it.
    if (top !== null && ball.y + r >= top && before <= top + 30) {
      ball.y = top - r * 0.85;
      return ball.vy > SLAM_SPEED ? "slam" : "snow";
    }
  }

  // Anywhere else it ends at the window's edge, in a puff of powder.
  if (ball.x < r || ball.x > world.width - r || ball.y > world.height - r) {
    ball.x = Math.max(r, Math.min(world.width - r, ball.x));
    ball.y = Math.min(world.height - r, ball.y);
    return "poof";
  }
  return "none";
}

/** Whether a point is on a ball (with a little slack, for small ones). */
export function hits(ball: Ball, x: number, y: number): boolean {
  return Math.hypot(x - ball.x, y - ball.y) <= radiusOf(ball.volume) + 5;
}

/**
 * Snowballs on the snow don't pass through each other. Rolling into one
 * pushes it along (pushed past the end of the box, it falls off); rolling
 * into one much smaller crushes it, and the rolling ball takes its snow.
 * Two resting on each other move apart.
 */
export function settleOnSnow(balls: Ball[], width: number): { crushed: Ball[]; fell: Ball[] } {
  const crushed = new Set<Ball>();
  const on = balls.filter((b) => b.state === "snow" || b.state === "roll");
  for (let pass = 0; pass < 4; pass++) {
    on.sort((a, b) => a.along - b.along);
    for (let i = 0; i < on.length - 1; i++) {
      const a = on[i];
      const b = on[i + 1];
      if (crushed.has(a) || crushed.has(b)) continue;
      const ra = radiusOf(a.volume);
      const rb = radiusOf(b.volume);
      const overlap = (ra + rb) * 0.9 - (b.along - a.along);
      if (overlap <= 0) continue;
      const roller = a.state === "roll" ? a : b.state === "roll" ? b : null;
      const other = roller === a ? b : a;
      if (roller && radiusOf(other.volume) < radiusOf(roller.volume) * 0.5) {
        roller.volume += other.volume * 0.8;
        crushed.add(other);
        continue;
      }
      // The rolling one holds its place; the other rolls out of its way.
      const pushA = roller === a ? 0 : roller === b ? overlap : overlap / 2;
      const pushB = overlap - pushA;
      a.along -= pushA;
      a.turn -= pushA / Math.max(1, ra);
      b.along += pushB;
      b.turn += pushB / Math.max(1, rb);
    }
  }
  // Past either end of the box there's nothing under it: pushed or rolled there, it falls.
  const fell = on.filter((b) => !crushed.has(b) && (b.along < 0 || b.along > width));
  return { crushed: [...crushed], fell };
}
