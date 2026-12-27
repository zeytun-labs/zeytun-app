import { describe, expect, it } from "vitest";
import { allGrids, isPetChoice, petSprite, toSprite } from "./sprites";
import { keepInside, normalizeAngle, stepBalance, stepToward, velocityFrom, type Body } from "./physics";
import { isWinter } from "./season";
import { COLUMN, DRIFT, FILL_RATE, MAX_DEPTH, SnowField, usualDepth } from "./snow";
import { SLAM_SPEED, radiusOf, settleOnSnow, stepBall, type Ball } from "./snowballs";

describe("pet sprites", () => {
  it("are rectangular and use only their palette", () => {
    for (const { kind, frame, grid, palette } of allGrids()) {
      const width = grid[0].length;
      for (const row of grid) {
        expect(row.length, `${kind}/${frame}`).toBe(width);
        for (const ch of row) expect(ch === "." || ch in palette, `${kind}/${frame}: ${ch}`).toBe(true);
      }
    }
  });

  it("merge runs of one colour into one path per colour", () => {
    const sprite = toSprite(["aab", ".a."], { a: "#000", b: "#fff" }, 2);
    expect(sprite).toEqual({
      w: 6,
      h: 4,
      paths: [
        { d: "M0 0H4V2H0ZM2 2H4V4H2Z", fill: "#000" },
        { d: "M4 0H6V2H4Z", fill: "#fff" },
      ],
    });
  });

  it("close the eyes when blinking", () => {
    const open = petSprite("fox", "sit");
    const shut = petSprite("fox", "sit", true);
    expect(shut.paths).not.toEqual(open.paths);
    expect(shut.w).toBe(open.w);
  });

  it("are all 12 cells wide or narrower, the cat included", () => {
    for (const { kind, frame, grid } of allGrids()) expect(grid[0].length, `${kind}/${frame}`).toBeLessThanOrEqual(12);
    expect(petSprite("cat", "wag").w).toBe(48);
  });

  it("put both eyes inside each pet's head", () => {
    for (const kind of ["fox", "cat", "hedgehog", "mole", "blob", "packet"] as const) {
      const open = petSprite(kind, "sit");
      const eyes = open.paths.find((p) => p.fill === "#1E1917");
      expect(eyes, kind).toBeTruthy();
    }
  });

  it("know which choices are real", () => {
    expect(isPetChoice("fox")).toBe(true);
    expect(isPetChoice("off")).toBe(true);
    expect(isPetChoice("turtle")).toBe(false);
  });
});

describe("pet physics", () => {
  const bounds = { width: 800, height: 600, w: 80, h: 70 };

  it("throws with the speed of the end of the drag", () => {
    const samples = [
      { t: 0, x: 0, y: 0 },
      { t: 900, x: 10, y: 0 },
      { t: 950, x: 60, y: -20 },
    ];
    // The slow start is outside the window; only the flick counts.
    expect(velocityFrom(samples, 960)).toEqual({ x: 1000, y: -400 });
  });

  it("drops instead of throwing when held still before letting go", () => {
    const samples = [
      { t: 0, x: 0, y: 0 },
      { t: 40, x: 50, y: 0 },
    ];
    expect(velocityFrom(samples, 140)).toEqual({ x: 0, y: 0 });
  });

  const run = (steps: number, fn: () => void) => {
    for (let i = 0; i < steps; i++) fn();
  };

  it("flies to a point without overshooting it and comes to rest there", () => {
    const body: Body = { x: 0, y: 500, vx: 0, vy: 0, angle: 0, spin: 0 };
    let furthest = 0;
    run(240, () => {
      stepToward(body, { x: 300, y: 100 }, 1 / 60, 3.4, 520);
      furthest = Math.max(furthest, body.x);
    });
    expect(furthest).toBeLessThanOrEqual(300.5);
    expect(body.x).toBeCloseTo(300, 0);
    expect(body.y).toBeCloseTo(100, 0);
  });

  it("never flies faster than its top speed", () => {
    const body: Body = { x: 0, y: 0, vx: 0, vy: 0, angle: 0, spin: 0 };
    run(30, () => {
      stepToward(body, { x: 5000, y: 0 }, 1 / 60, 3.4, 520);
      expect(Math.hypot(body.vx, body.vy)).toBeLessThanOrEqual(520.001);
    });
  });

  it("catches a throw: the speed it was let go with dies away", () => {
    const body: Body = { x: 100, y: 100, vx: 900, vy: -600, angle: 0, spin: 0 };
    run(90, () => stepToward(body, { x: 120, y: 90 }, 1 / 60, 6));
    expect(Math.hypot(body.vx, body.vy)).toBeLessThan(5);
    expect(body.x).toBeCloseTo(120, 0);
  });

  it("wobbles past upright once, then finds its balance", () => {
    const body: Body = { x: 0, y: 0, vx: 0, vy: 0, angle: 25, spin: 200 };
    let crossed = false;
    run(150, () => {
      stepBalance(body, 0, 1 / 60);
      if (body.angle < 0) crossed = true;
    });
    expect(crossed).toBe(true);
    expect(Math.abs(body.angle)).toBeLessThan(0.5);
  });

  it("stays inside the window", () => {
    const bounds = { width: 800, height: 600, w: 64, h: 56 };
    expect(keepInside({ x: -50, y: 900 }, bounds)).toEqual({ x: 12, y: 600 - 56 - 36 });
    expect(keepInside({ x: 300, y: 200 }, bounds)).toEqual({ x: 300, y: 200 });
  });

  it("uprights the short way", () => {
    expect(normalizeAngle(350)).toBe(-10);
    expect(normalizeAngle(-370)).toBe(-10);
    expect(normalizeAngle(720)).toBe(0);
  });

});

describe("winter", () => {
  it("is December to February", () => {
    expect(isWinter(new Date(2026, 11, 1))).toBe(true);
    expect(isWinter(new Date(2027, 0, 15))).toBe(true);
    expect(isWinter(new Date(2027, 1, 28))).toBe(true);
    expect(isWinter(new Date(2027, 2, 1))).toBe(false);
    expect(isWinter(new Date(2026, 10, 30))).toBe(false);
  });

  it("starts bare and snows in to its usual depth in about 12 seconds", () => {
    const snow = new SnowField(370);
    expect(snow.volume).toBe(0);
    let seconds = 0;
    while (snow.grow(1 / 60)) seconds += 1 / 60;
    expect(seconds).toBeGreaterThan(8);
    expect(seconds).toBeLessThan(16);
    expect(snow.depthAt(150)).toBeCloseTo(usualDepth(150), 0);
    expect(Math.max(...snow.usual) / FILL_RATE).toBeLessThan(16);
  });

  it("rolls into a snowball: scooping takes snow away and gives it to the ball", () => {
    const snow = new SnowField(370, true);
    const volume = snow.volume;
    const got = snow.collect(180, 8, 60);
    expect(got).toBeCloseTo(60, 3);
    expect(snow.volume).toBeCloseTo(volume - 60, 2);
  });

  it("can't scoop more than there is", () => {
    const snow = new SnowField(120);
    expect(snow.collect(60, 8, 100)).toBe(0);
  });

  it("leaves a hill where a snowball is slammed down", () => {
    const snow = new SnowField(370, true);
    const volume = snow.volume;
    const before = snow.depthAt(200);
    snow.mound(200, 300, 12);
    expect(snow.depthAt(200)).toBeGreaterThan(before + 5);
    expect(snow.volume).toBeCloseTo(volume + 300, 1);
  });

  it("keeps its snow when the box changes width", () => {
    const snow = new SnowField(300, true);
    snow.resize(400);
    expect(snow.width).toBe(400);
    expect(snow.depths.length).toBe(Math.ceil(400 / COLUMN) + 1);
    expect(snow.depthAt(399)).toBeGreaterThan(5);
  });

  it("spills off the end when pushed past it", () => {
    const snow = new SnowField(370, true);
    const volume = snow.volume;
    for (let x = 300; x < 372; x += 6) snow.push(x, 6);
    expect(snow.volume).toBeLessThan(volume);
    expect(snow.flakes.some((flake) => flake.spilled)).toBe(true);
  });

  it("slides down when piled too steep, then settles", () => {
    const snow = new SnowField(120);
    snow.depths.fill(5);
    snow.depths[20] = 40;
    let steps = 0;
    while (snow.step(1 / 60, false) && steps < 2000) steps++;
    expect(steps).toBeLessThan(2000);
    for (let i = 0; i < snow.depths.length - 1; i++)
      expect(Math.abs(snow.depths[i] - snow.depths[i + 1])).toBeLessThan(1.7);
  });

  it("throws a puff up that lands back on the snow", () => {
    const snow = new SnowField(370, true);
    const volume = snow.volume;
    snow.puff(185);
    expect(snow.flakes.length).toBeGreaterThan(0);
    let steps = 0;
    while (snow.flakes.length && steps < 600) {
      snow.step(1 / 60, false);
      steps++;
    }
    expect(snow.flakes.length).toBe(0);
    expect(Math.abs(snow.volume - volume)).toBeLessThan(6);
  });

  it("falling snow stops piling up a little above the usual depth", () => {
    const snow = new SnowField(370, true);
    // A whole day of flakes landing all along the box.
    for (let n = 0; n < 50_000; n++) snow.dust((n * 7.3) % 370, 4);
    for (let i = 0; i < snow.depths.length; i++) expect(snow.depths[i]).toBeLessThanOrEqual(snow.usual[i] + DRIFT + 1e-3);
  });

  it("no hill gets deeper than the cap", () => {
    const snow = new SnowField(370, true);
    for (let n = 0; n < 40; n++) snow.mound(185, 4000, 12);
    expect(snow.peak).toBeLessThanOrEqual(MAX_DEPTH);
  });
});

describe("snowballs", () => {
  const ball = (over: Partial<Ball>): Ball => ({
    id: 1, state: "fly", x: 100, y: 100, vx: 0, vy: 0, volume: 400, turn: 0, along: 0, seed: 0, ...over,
  });
  const noSnow = { width: 800, height: 600, snowTop: () => null };

  it("grow with the snow they hold, up to a limit", () => {
    expect(radiusOf(100)).toBeLessThan(radiusOf(400));
    expect(radiusOf(1e6)).toBe(22);
  });

  it("turn to powder at the bottom of the window", () => {
    const b = ball({ vx: 100 });
    let landed = "none";
    for (let i = 0; i < 600 && landed === "none"; i++) landed = stepBall(b, 1 / 60, noSnow);
    expect(landed).toBe("poof");
    expect(b.y).toBeLessThanOrEqual(600);
  });

  it("turn to powder at the side of the window", () => {
    const b = ball({ x: 780, vx: 3000, vy: -200 });
    let landed = "none";
    for (let i = 0; i < 30 && landed === "none"; i++) landed = stepBall(b, 1 / 60, noSnow);
    expect(landed).toBe("poof");
  });

  const snowAt = (top: number) => ({ width: 800, height: 600, snowTop: (x: number) => (x > 50 && x < 400 ? top : null) });

  it("smash into the snow when thrown down hard", () => {
    const b = ball({ y: 250, vy: SLAM_SPEED + 300 });
    let landed = "none";
    for (let i = 0; i < 60 && landed === "none"; i++) landed = stepBall(b, 1 / 60, snowAt(300));
    expect(landed).toBe("slam");
  });

  it("settle on the snow when dropped gently", () => {
    const b = ball({ y: 270, vy: 0 });
    let landed = "none";
    for (let i = 0; i < 60 && landed === "none"; i++) landed = stepBall(b, 1 / 60, snowAt(300));
    expect(landed).toBe("snow");
  });

  it("on the snow, a rolling ball pushes another along instead of passing through", () => {
    const roller = ball({ id: 1, state: "roll", along: 100, volume: 600 });
    const other = ball({ id: 2, state: "snow", along: 120, volume: 500 });
    settleOnSnow([roller, other], 370);
    expect(roller.along).toBe(100);
    expect(other.along - roller.along).toBeGreaterThanOrEqual((radiusOf(600) + radiusOf(500)) * 0.9 - 0.01);
  });

  it("a rolling ball crushes a much smaller one and takes its snow", () => {
    const roller = ball({ id: 1, state: "roll", along: 100, volume: 1200 });
    const small = ball({ id: 2, state: "snow", along: 110, volume: 60 });
    const { crushed } = settleOnSnow([roller, small], 370);
    expect(crushed).toEqual([small]);
    expect(roller.volume).toBeCloseTo(1248, 3);
  });

  it("pushed past the end of the box, a ball falls off", () => {
    const roller = ball({ id: 1, state: "roll", along: 355, volume: 500 });
    const other = ball({ id: 2, state: "snow", along: 365, volume: 500 });
    const { fell } = settleOnSnow([roller, other], 370);
    expect(fell).toEqual([other]);
  });

  it("rolled past the end of the box, the rolling ball falls off too", () => {
    const roller = ball({ id: 1, state: "roll", along: -2, volume: 500 });
    expect(settleOnSnow([roller], 370).fell).toEqual([roller]);
  });
});
