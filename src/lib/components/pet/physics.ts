// How the pet moves on its jets after it is let go: it steadies itself, then
// flies home. Pure functions so they can be tested without a browser.

/** A pet in the air on its jets. */
export interface Body {
  x: number;
  y: number;
  vx: number;
  vy: number;
  angle: number;
  /** How fast it is turning, degrees per second. */
  spin: number;
}

export interface Bounds {
  /** The window. */
  width: number;
  height: number;
  /** The pet. */
  w: number;
  h: number;
}

export interface Sample {
  t: number;
  x: number;
  y: number;
}

const MAX_SPEED = 2600;
/** Only the end of a drag counts, or a slow drag then a flick would average out. */
const SAMPLE_WINDOW_MS = 90;
/** Held still this long before letting go means dropped, not thrown. */
const STILL_MS = 60;

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

export function trimSamples(samples: Sample[], now: number): Sample[] {
  return samples.filter((sample) => now - sample.t <= SAMPLE_WINDOW_MS);
}

/** Pixels per second at the moment of letting go. */
export function velocityFrom(samples: Sample[], now: number): { x: number; y: number } {
  const recent = trimSamples(samples, now);
  if (recent.length < 2) return { x: 0, y: 0 };
  const first = recent[0];
  const last = recent[recent.length - 1];
  const dt = last.t - first.t;
  if (dt < 10 || now - last.t > STILL_MS) return { x: 0, y: 0 };
  return {
    x: clamp(((last.x - first.x) / dt) * 1000, -MAX_SPEED, MAX_SPEED),
    y: clamp(((last.y - first.y) / dt) * 1000, -MAX_SPEED, MAX_SPEED),
  };
}

/**
 * Jets pull it toward a point like a soft spring: quick to start, slowing
 * down as it arrives, never faster than `maxSpeed`. Returns the pull, which
 * tells how hard the jets work and which way it should lean.
 */
export function stepToward(
  body: Body,
  target: { x: number; y: number },
  dt: number,
  stiffness: number,
  maxSpeed = Infinity,
) {
  const ax = stiffness * stiffness * (target.x - body.x) - 2 * stiffness * body.vx;
  const ay = stiffness * stiffness * (target.y - body.y) - 2 * stiffness * body.vy;
  body.vx += ax * dt;
  body.vy += ay * dt;
  const speed = Math.hypot(body.vx, body.vy);
  if (speed > maxSpeed) {
    body.vx *= maxSpeed / speed;
    body.vy *= maxSpeed / speed;
  }
  body.x += body.vx * dt;
  body.y += body.vy * dt;
  return { ax, ay };
}

/** Leans toward an angle with a little overshoot: it finds its balance. */
export function stepBalance(body: Body, lean: number, dt: number) {
  body.spin += (110 * (lean - body.angle) - 9 * body.spin) * dt;
  body.angle += body.spin * dt;
}

/** Keeps a point where the whole pet stays in the window. */
export function keepInside(point: { x: number; y: number }, bounds: Bounds, margin = 12) {
  return {
    x: clamp(point.x, margin, Math.max(margin, bounds.width - bounds.w - margin)),
    y: clamp(point.y, margin, Math.max(margin, bounds.height - bounds.h - margin * 3)),
  };
}

export const easeOut = (t: number) => 1 - (1 - t) ** 3;

/** The same turn, between -180 and 180, so it uprights the short way. */
export function normalizeAngle(angle: number): number {
  const turned = ((angle % 360) + 540) % 360 - 180;
  return turned === -180 ? 180 : turned;
}

export const easeInOut = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);
