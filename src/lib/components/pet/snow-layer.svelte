<script lang="ts">
  // Snow on the box under the power button, and snowballs. Press on the snow
  // and drag along it to roll a snowball that grows as it picks up snow. Lift
  // it off and throw it: slam it into the snow and it leaves a hill, drop it
  // gently and it sits there, miss and it lands at the bottom of the window
  // in a puff of powder. Hit the pet with one and it notices. A click throws up
  // a puff. The snow comes back by itself.
  //
  // Everything is drawn on one canvas over the window (under dialogs), so
  // thrown snowballs can go anywhere; the snow itself is clipped to its card.
  import { onDestroy, onMount } from "svelte";
  import { onNavigate } from "$app/navigation";
  import { prefersReducedMotion } from "svelte/motion";
  import { petTarget, onStir } from "./snow-bus";
  import { trimSamples, velocityFrom, type Sample } from "./physics";
  import { COLUMN } from "./snow";
  import { SLAM_SPEED, hits, radiusOf, settleOnSnow, stepBall, type Ball } from "./snowballs";
  import { burst, fieldFor, winter } from "./winter";

  let {
    level = $bindable(0),
    seatRight = 0,
    seatWidth = 0,
  }: {
    /** Depth of snow under the pet's seat, so it sits on top of it. */
    level?: number;
    /** Where the pet sits: its distance from the right end, and its width. */
    seatRight?: number;
    seatWidth?: number;
  } = $props();

  /** The bottom of the snow is this far below the top of the box. */
  const BASE = 2;
  /** The box's corner radius: the snow follows it down at both ends. */
  const CORNER = 20;
  /** How far the box's top edge has curved down at a point along it. */
  function drop(local: number) {
    const edge = Math.min(local, geo.width - local);
    if (edge >= CORNER) return 0;
    const e = Math.max(0, edge);
    return CORNER - Math.sqrt(CORNER * CORNER - (CORNER - e) ** 2);
  }

  let anchor: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let ctx: CanvasRenderingContext2D | null = null;
  const reduced = $derived(prefersReducedMotion.current);
  /** The area you can grab the snow in reaches a little above its top. */
  let reach = $state(36);

  // ── Geometry, measured every frame (the box moves, the card scrolls) ──
  let geo = { left: 0, top: 0, width: 0, clip: new DOMRect() };
  /**
   * The canvas sits on the body, outside the page, so the page's own fade and
   * slide don't reach it. Copy the page's opacity onto it, and keep the loop
   * running while the page animates, so the snow leaves and arrives with it.
   */
  let fading = 0;
  const page = () => anchor.closest("main");
  const pageMoving = () => page()?.getAnimations().some((a) => a.playState === "running") ?? false;
  function measure(follow = true) {
    const box = anchor.getBoundingClientRect();
    const card = anchor.closest("section")?.getBoundingClientRect() ?? new DOMRect(0, 0, innerWidth, innerHeight);
    const changed = box.left !== geo.left || box.top !== geo.top || box.width !== geo.width;
    geo = { left: box.left, top: box.top, width: box.width, clip: card };
    if (!follow) return changed;
    const host = page();
    const alpha = host ? Number(getComputedStyle(host).opacity) : 1;
    if (alpha !== fading) {
      fading = alpha;
      canvas.style.opacity = String(alpha);
    }
    return changed;
  }
  const field = () => fieldFor(Math.max(24, geo.width), reduced);
  const baseY = () => geo.top + BASE;
  const snowTop = (x: number) => {
    const local = x - geo.left;
    if (local < 2 || local > geo.width - 2) return null;
    if (baseY() < geo.clip.top || baseY() > geo.clip.bottom) return null;
    return baseY() + drop(local) - field().depthAt(local);
  };

  // ── Textures ──
  let theme = "";
  let snowPaint: CanvasPattern | string = "#ECECEC";
  function textures() {
    const dark = document.documentElement.classList.contains("dark");
    const next = dark ? "dark" : "light";
    if (next === theme || !ctx) return;
    theme = next;
    const tile = document.createElement("canvas");
    tile.width = tile.height = 96;
    const t = tile.getContext("2d")!;
    t.fillStyle = dark ? "#ECECEC" : "#FFFFFF";
    t.fillRect(0, 0, 96, 96);
    // Grain: tiny specks, a few darker, a few brighter.
    // Faint grain, soft enough to read as powder rather than sand.
    for (let i = 0; i < 700; i++) {
      t.fillStyle = `rgba(0,0,0,${0.012 + Math.random() * 0.03})`;
      t.beginPath();
      t.arc(Math.random() * 96, Math.random() * 96, 0.5 + Math.random() * 0.8, 0, Math.PI * 2);
      t.fill();
    }
    snowPaint = ctx.createPattern(tile, "repeat") ?? (dark ? "#ECECEC" : "#FFFFFF");
  }

  // ── Drawing ──
  function resize() {
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(innerWidth * dpr);
    canvas.height = Math.round(innerHeight * dpr);
    canvas.style.width = `${innerWidth}px`;
    canvas.style.height = `${innerHeight}px`;
    ctx = canvas.getContext("2d");
    ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
    theme = "";
    draw();
  }

  /** The outline, smoothed a little more than the snow itself, so it looks soft. */
  function pilePath(c: CanvasRenderingContext2D) {
    const d = field().depths;
    const last = d.length - 1;
    const soft = Array.from(d, (_, i) => {
      const at = (k: number) => d[Math.max(0, Math.min(last, k))];
      return (at(i - 2) + 2 * at(i - 1) + 3 * at(i) + 2 * at(i + 1) + at(i + 2)) / 9;
    });
    const y0 = baseY();
    const local = (i: number) => Math.max(2, Math.min(geo.width - 2, i * COLUMN));
    const x = (i: number) => geo.left + local(i);
    const bottom = (i: number) => y0 + drop(local(i));
    const top = (i: number) => bottom(i) - soft[i];
    c.beginPath();
    c.moveTo(x(0), bottom(0));
    c.quadraticCurveTo(x(0) - 1.5, top(0), x(0) + 2, top(0));
    for (let i = 0; i < last; i++) {
      c.quadraticCurveTo(x(i), top(i), (x(i) + x(i + 1)) / 2, (top(i) + top(i + 1)) / 2);
    }
    c.quadraticCurveTo(x(last) + 1.5, top(last), x(last), bottom(last));
    // Back along the box's top edge, around its rounded corners.
    for (let i = last; i >= 0; i--) c.lineTo(x(i), bottom(i));
    c.closePath();
  }

  function drawBall(c: CanvasRenderingContext2D, ball: Ball) {
    const r = radiusOf(ball.volume);
    if (r < 1.5) return;
    c.save();
    c.translate(ball.x, ball.y);
    c.rotate(ball.turn);
    c.beginPath();
    for (let k = 0; k <= 28; k++) {
      const a = (k / 28) * Math.PI * 2;
      const rr = r * (1 + 0.05 * Math.sin(3 * a + ball.seed) + 0.03 * Math.sin(5 * a + ball.seed * 2));
      if (k === 0) c.moveTo(rr, 0);
      else c.lineTo(Math.cos(a) * rr, Math.sin(a) * rr);
    }
    c.closePath();
    c.fillStyle = snowPaint;
    c.fill();
    c.rotate(-ball.turn);
    // Shade: light from the top left.
    const shade = c.createRadialGradient(-r * 0.4, -r * 0.45, r * 0.1, 0, 0, r * 1.1);
    shade.addColorStop(0, "rgba(255,255,255,0.2)");
    shade.addColorStop(1, "rgba(0,0,0,0.1)");
    c.fillStyle = shade;
    c.fill();
    if (theme === "light") {
      c.strokeStyle = "rgba(0,0,0,0.12)";
      c.lineWidth = 1;
      c.stroke();
    }
    c.restore();
  }

  function draw() {
    if (!ctx || !anchor) return;
    const c = ctx;
    textures();
    c.clearRect(0, 0, innerWidth, innerHeight);
    const f = field();

    c.save();
    c.beginPath();
    c.rect(geo.clip.left, geo.clip.top, geo.clip.width, geo.clip.height);
    c.clip();
    if (f.volume > 1) {
      pilePath(c);
      // A soft, slightly fuzzy edge, like fresh snow.
      c.shadowColor = theme === "light" ? "rgba(0,0,0,0.12)" : "rgba(255,255,255,0.35)";
      c.shadowBlur = 3;
      c.fillStyle = snowPaint;
      c.fill();
      c.shadowBlur = 0;
      c.shadowColor = "transparent";
      const shade = c.createLinearGradient(0, baseY() - 18, 0, baseY() + CORNER);
      shade.addColorStop(0, "rgba(255,255,255,0)");
      shade.addColorStop(1, "rgba(0,0,0,0.06)");
      c.fillStyle = shade;
      c.fill();
    }
    for (const ball of winter.balls) if (ball.state === "snow" || ball.state === "roll") drawBall(c, ball);
    c.fillStyle = theme === "light" ? "#FFFFFF" : "#F2F2F2";
    for (const flake of f.flakes) {
      c.globalAlpha = flake.spilled ? Math.max(0, 1 - flake.age / 1.6) : 1;
      c.beginPath();
      c.arc(geo.left + flake.x, baseY() + drop(flake.x) - flake.y, flake.size / 2, 0, Math.PI * 2);
      c.fill();
    }
    c.globalAlpha = 1;
    c.restore();

    for (const ball of winter.balls) if (ball.state === "held" || ball.state === "fly") drawBall(c, ball);
    c.fillStyle = theme === "light" ? "#FFFFFF" : "#F2F2F2";
    for (const bit of winter.bursts) {
      c.globalAlpha = Math.max(0, 1 - bit.age / life(bit)) * (bit.powder ? 0.8 : 1);
      c.beginPath();
      c.arc(bit.x, bit.y, bit.size / 2, 0, Math.PI * 2);
      c.fill();
    }
    c.globalAlpha = 1;
  }

  // ── The loop: runs only while something moves or snows in ──
  let raf = 0;
  let last = 0;
  function wake() {
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }

  function frame(now: number) {
    raf = 0;
    const dt = Math.min(0.033, (now - last) / 1000);
    last = now;
    measure();
    const f = field();
    let moving = f.step(dt, !document.hidden);

    const world = { width: innerWidth, height: innerHeight, snowTop };
    const pet = petTarget();
    const petBox = pet?.rect() ?? null;

    // Snowballs on the snow push each other along, or get crushed.
    const { crushed, fell } = settleOnSnow(winter.balls, geo.width);
    for (const ball of crushed) {
      burst(ball.x, ball.y, radiusOf(ball.volume) * 0.5);
      remove(ball);
      moving = true;
    }
    for (const ball of fell) {
      // Off the corner: it tumbles down and turns to powder at the bottom.
      // Rolled off by hand, it leaves the hand too.
      if (press?.ball === ball) endPress();
      ball.state = "fly";
      ball.vx = ball.along < 0 ? -90 : 90;
      ball.vy = -60;
      moving = true;
    }
    for (const ball of [...winter.balls]) {
      const r = radiusOf(ball.volume);
      if (ball.state === "roll" || ball.state === "snow") {
        const nextX = geo.left + ball.along;
        if (Math.abs(nextX - ball.x) > 0.3 && ball.state === "snow") moving = true;
        ball.x = nextX;
        ball.y = (snowTop(nextX) ?? baseY() + 10) - r * 0.8;
        if (ball.state === "roll") moving = true;
        continue;
      }
      if (ball.state === "held") {
        moving = true;
        continue;
      }
      const landing = stepBall(ball, dt, world);
      if (ball.state === "fly") {
        moving = true;
        // Hit a snowball sitting on the snow: knocks it off, and breaks.
        const target = winter.balls.find(
          (other) => other.state === "snow" && Math.hypot(other.x - ball.x, other.y - ball.y) < (r + radiusOf(other.volume)) * 0.85,
        );
        if (target) {
          target.state = "fly";
          target.vx = ball.vx * 0.6;
          target.vy = Math.min(ball.vy * 0.3, -180);
          burst(ball.x, ball.y, r * 0.7);
          remove(ball);
          continue;
        }
        if (petBox && pet && circleHitsRect(ball.x, ball.y, r, petBox)) {
          burst(ball.x, ball.y, r);
          remove(ball);
          pet.bonk();
          continue;
        }
      }
      if (landing === "slam") slam(ball);
      else if (landing === "snow") {
        ball.state = "snow";
        ball.along = ball.x - geo.left;
        ball.vx = ball.vy = 0;
      } else if (landing === "poof") {
        burst(ball.x, ball.y, r, true);
        remove(ball);
      }
    }

    // Bits fall; powder slows down fast and drifts away.
    winter.bursts = winter.bursts
      .map((b) => {
        const drag = b.powder ? Math.max(0, 1 - 3.5 * dt) : 1;
        return {
          ...b,
          age: b.age + dt,
          x: b.x + b.vx * dt,
          y: b.y + b.vy * dt,
          vx: b.vx * drag,
          vy: (b.vy + (b.powder ? 160 : 1400) * dt) * drag,
        };
      })
      .filter((b) => b.age < life(b));
    if (winter.bursts.length) moving = true;

    const want = Math.max(36, Math.ceil(f.peak) + 14);
    if (want !== reach) reach = want;
    if (seatWidth) {
      const next = f.levelUnder(geo.width - seatRight - seatWidth + 8, geo.width - seatRight - 8);
      if (Math.abs(next - level) > 0.2) level = next;
    }
    draw();
    if (moving || pageMoving()) raf = requestAnimationFrame(frame);
  }

  /** Smashed into the snow: it becomes a hill there, and bits fly. */
  function slam(ball: Ball) {
    const r = radiusOf(ball.volume);
    const at = ball.x - geo.left;
    const f = field();
    f.mound(at, ball.volume * 0.85, r);
    f.puff(at, 0.8 + r / 14);
    burst(ball.x, (snowTop(ball.x) ?? ball.y) - 2, r * 0.6);
    remove(ball);
  }

  const life = (bit: { powder: boolean }) => (bit.powder ? 1.3 : 0.9);

  function circleHitsRect(x: number, y: number, r: number, box: DOMRect) {
    const nx = Math.max(box.left, Math.min(x, box.right));
    const ny = Math.max(box.top, Math.min(y, box.bottom));
    return Math.hypot(x - nx, y - ny) < r * 0.8;
  }

  function remove(ball: Ball) {
    winter.balls = winter.balls.filter((b) => b !== ball);
  }

  // ── Pointer ──
  let press: { ball: Ball; ox: number; oy: number; travel: number } | null = null;
  let samples: Sample[] = [];

  function start(event: PointerEvent) {
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
    samples = [{ t: performance.now(), x: event.clientX, y: event.clientY }];
    wake();
  }

  function pick(ball: Ball, event: PointerEvent) {
    ball.state = "held";
    ball.vx = ball.vy = 0;
    // Bring it to the front.
    winter.balls = [...winter.balls.filter((b) => b !== ball), ball];
    press = { ball, ox: event.clientX - ball.x, oy: event.clientY - ball.y, travel: 99 };
    start(event);
  }

  /** On the snow: pick up a snowball there, or start rolling a new one. */
  function downOnSnow(event: PointerEvent) {
    if (event.button !== 0) return;
    event.preventDefault();
    measure();
    const resting = [...winter.balls].reverse().find((b) => b.state === "snow" && hits(b, event.clientX, event.clientY));
    if (resting) return pick(resting, event);
    const along = event.clientX - geo.left;
    const f = field();
    const volume = f.collect(along, 4, 40);
    const ball: Ball = {
      id: winter.nextBall++,
      state: "roll",
      x: event.clientX,
      y: event.clientY,
      vx: 0,
      vy: 0,
      volume,
      turn: 0,
      along,
      seed: Math.random() * 10,
    };
    winter.balls = [...winter.balls, ball];
    press = { ball, ox: 0, oy: 0, travel: 0 };
    start(event);
  }

  /** Snowballs out in the window can be picked up from anywhere. */
  function downAnywhere(event: PointerEvent) {
    if (event.button !== 0) return;
    const ball = [...winter.balls]
      .reverse()
      .find((b) => b.state === "fly" && hits(b, event.clientX, event.clientY));
    if (!ball) return;
    event.preventDefault();
    event.stopPropagation();
    pick(ball, event);
  }

  function move(event: PointerEvent) {
    if (!press) return;
    const { ball } = press;
    const now = performance.now();
    samples = trimSamples([...samples, { t: now, x: event.clientX, y: event.clientY }], now);
    if (ball.state === "roll") {
      const r = radiusOf(ball.volume);
      // No wall at the ends: past the edge of the box, it falls off.
      const along = event.clientX - geo.left;
      const dx = along - ball.along;
      press.travel += Math.abs(dx);
      ball.along = along;
      ball.turn += dx / Math.max(2, r);
      // Rolling picks up snow; a bigger ball picks up more.
      if (dx && along >= 0 && along <= geo.width)
        ball.volume += field().collect(along, Math.max(4, r * 0.9), Math.abs(dx) * (0.9 + r * 0.12));
      // Pulled up off the snow: now it is held.
      if (event.clientY < ball.y - r - 26) {
        press.travel = 99;
        ball.state = "held";
        press.ox = 0;
        press.oy = 0;
        ball.x = event.clientX;
        ball.y = event.clientY;
      }
    } else if (ball.state === "held") {
      ball.x = event.clientX - press.ox;
      ball.y = event.clientY - press.oy;
      // Brought down onto the snow: hard, it smashes; gently, it rides on top.
      const top = snowTop(ball.x);
      const r = radiusOf(ball.volume);
      if (top !== null && ball.y + r * 0.85 > top && ball.y < top + 80) {
        if (velocityFrom(samples, now).y > SLAM_SPEED * 0.7) {
          endPress();
          slam(ball);
          wake();
          return;
        }
        ball.y = top - r * 0.85;
      }
    }
    wake();
  }

  function endPress() {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", up);
    press = null;
  }

  function up() {
    if (!press) return endPress();
    const { ball, travel } = press;
    endPress();
    const f = field();
    if (ball.state === "roll") {
      if (travel < 3) {
        // Just a click: the snow goes back, and some of it flies up.
        f.add(ball.along, ball.volume);
        f.puff(ball.along, 1.2);
        remove(ball);
      } else if (radiusOf(ball.volume) < 3) {
        f.add(ball.along, ball.volume);
        remove(ball);
      } else ball.state = "snow";
    } else if (ball.state === "held") {
      const v = velocityFrom(samples, performance.now());
      // Let go resting on the snow: it stays there.
      const top = snowTop(ball.x);
      if (top !== null && Math.abs(ball.y + radiusOf(ball.volume) * 0.85 - top) < 1 && v.y >= -60) {
        ball.state = "snow";
        ball.along = ball.x - geo.left;
        return wake();
      }
      ball.vx = v.x * 0.9;
      ball.vy = v.y * 0.9;
      ball.state = "fly";
    }
    wake();
  }

  // The pet's jets and landings stir the snow.
  const stop = onStir(({ kind, clientX, strength }) => {
    measure();
    const x = clientX - geo.left;
    if (x < -20 || x > geo.width + 20) return;
    if (kind === "blow") field().blow(x, strength);
    else if (kind === "add") field().add(x, strength);
    else if (kind === "dust") field().dust(x, strength);
    else field().puff(x, strength);
    wake();
  });

  // Leaving Home: the page fades out before it goes, and the snow with it.
  onNavigate(() => wake());

  let poll = 0;
  onMount(() => {
    document.body.appendChild(canvas);
    winter.anchor = anchor;
    measure(false);
    resize();
    wake();
    // The box can move without anything here moving (the card scrolls, the
    // picker changes height). Look now and then, and on scroll.
    poll = window.setInterval(() => {
      if (!raf && measure()) draw();
    }, 250);
    const onScroll = () => {
      if (!raf) {
        measure();
        draw();
      }
    };
    // The box changes height when Zeytun turns on or off: follow it smoothly.
    const observer = new ResizeObserver(() => {
      measure();
      if (!raf) draw();
    });
    if (anchor.parentElement) observer.observe(anchor.parentElement);
    window.addEventListener("resize", resize);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("pointerdown", downAnywhere, true);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", resize);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("pointerdown", downAnywhere, true);
    };
  });

  onDestroy(() => {
    stop();
    cancelAnimationFrame(raf);
    clearInterval(poll);
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", up);
    if (winter.anchor === anchor) winter.anchor = null;
    canvas?.remove();
    // Whatever was in hand stays where it was.
    for (const ball of winter.balls) if (ball.state === "held" || ball.state === "roll") ball.state = ball.state === "roll" ? "snow" : "fly";
  });

</script>

<div bind:this={anchor} class="pointer-events-none absolute inset-x-0 top-0 h-0">
  <div class="hit" style:height="{reach}px" role="presentation" onpointerdown={downOnSnow}></div>
</div>
<!-- Hidden until the first frame reads the page's opacity: when Home opens,
     its fade-in only starts after this mounts. -->
<canvas bind:this={canvas} class="snow-canvas" style:opacity="0" aria-hidden="true"></canvas>

<style>
  .hit {
    position: absolute;
    left: -4px;
    right: -4px;
    bottom: -2px;
    pointer-events: auto;
    touch-action: none;
    cursor: grab;
  }
  .snow-canvas {
    position: fixed;
    left: 0;
    top: 0;
    z-index: 40;
    pointer-events: none;
  }
</style>
