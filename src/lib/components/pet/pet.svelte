<script lang="ts">
  // A pet that sits on the box under the power button. Click it and it does
  // its own little thing. Grab it, from its seat or out of the air, and carry
  // it anywhere in the window. Let go and it never falls: its jets fire, it
  // finds its balance, flies back over its seat and comes down gently.
  import { onDestroy } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import Sprite from "./sprite.svelte";
  import { flameSprites, petSprite, type PetFrame, type PetKind } from "./sprites";
  import {
    easeInOut,
    keepInside,
    normalizeAngle,
    stepBalance,
    stepToward,
    trimSamples,
    velocityFrom,
    type Body,
    type Sample,
  } from "./physics";
  import { setPetTarget, stirSnow } from "./snow-bus";

  let {
    kind,
    lift = 0,
    class: className = "",
    style = "",
  }: { kind: PetKind; lift?: number; class?: string; style?: string } = $props();

  type Mode = "seat" | "held" | "air";
  type Phase = "steady" | "wait" | "home" | "descend";
  type Act = "hop" | "pounce" | "curl" | "dive" | "boing" | "split" | "land";

  const REACTION: Record<PetKind, { act: Act; ms: number }> = {
    fox: { act: "hop", ms: 620 },
    cat: { act: "pounce", ms: 760 },
    hedgehog: { act: "curl", ms: 900 },
    mole: { act: "dive", ms: 1100 },
    blob: { act: "boing", ms: 700 },
    packet: { act: "split", ms: 900 },
  };
  const DRAG_START_PX = 4;
  /** At least this long finding its balance before heading home. */
  const STEADY_MS = 650;
  /** It flies to this far above its seat, then comes straight down. */
  const HOVER_GAP = 30;
  const DESCEND_MS = 700;
  const HOME_SPEED = 520;
  /** After its seat moves, it waits this long for it to stay put before landing. */
  const SETTLE_MS = 1000;

  let mode = $state<Mode>("seat");
  let pos = $state({ x: 0, y: 0, angle: 0 });
  let pose = $state<PetFrame | null>(null);
  let blink = $state(false);
  let wag = $state(false);
  let act = $state<Act | null>(null);
  /** How hard the jets push, 0 to about 1.6. Sets the flame length. */
  let throttle = $state(0);
  let flicker = $state(0);
  let smoke = $state.raw<{ id: number; x: number; y: number; size: number; age: number }[]>([]);
  let seat: HTMLElement;

  const base = $derived(petSprite(kind));
  const sprite = $derived(petSprite(kind, pose ?? (wag ? "wag" : "sit"), blink));
  const reduced = $derived(prefersReducedMotion.current);

  const timers = new Set<number>();
  function later(ms: number, run: () => void) {
    const id = window.setTimeout(() => {
      timers.delete(id);
      run();
    }, ms);
    timers.add(id);
  }

  // ── Idle: blink now and then; the fox wags its tail, the cat flicks its ──
  $effect(() => {
    if (reduced) return;
    let id = 0;
    const next = () => {
      id = window.setTimeout(() => {
        if (!document.hidden) {
          blink = true;
          later(140, () => (blink = false));
        }
        next();
      }, 2200 + Math.random() * 4000);
    };
    next();
    return () => clearTimeout(id);
  });

  $effect(() => {
    if ((kind !== "fox" && kind !== "cat") || reduced) return;
    let id = 0;
    const next = () => {
      id = window.setTimeout(() => {
        if (!document.hidden && mode === "seat" && !act) wagTail(kind === "cat" ? 2 : 4, kind === "cat" ? 220 : 130);
        next();
      }, 4000 + Math.random() * 5000);
    };
    next();
    return () => clearTimeout(id);
  });

  function wagTail(times: number, beat = 130) {
    for (let i = 0; i < times * 2; i++) later(i * beat, () => (wag = i % 2 === 0));
    later(times * 2 * beat, () => (wag = false));
  }

  const seatMiddle = () => {
    const box = seat.getBoundingClientRect();
    return box.left + box.width / 2;
  };

  // ── Click: each pet's own reaction ──
  function react() {
    if (act || reduced) return;
    const { act: next, ms } = REACTION[kind];
    act = next;
    if (kind === "hedgehog") pose = "ball";
    if (kind === "fox") {
      wagTail(3);
      later(ms * 0.55, () => stirSnow("puff", seatMiddle(), 0.5));
    }
    // The mole throws up snow as it dives in, and again as it comes out.
    if (kind === "mole") {
      later(ms * 0.2, () => stirSnow("puff", seatMiddle(), 0.8));
      later(ms * 0.68, () => stirSnow("puff", seatMiddle(), 0.6));
    }
    // The cat crouches, tail up, then pounces and lands in a puff.
    if (kind === "cat") {
      wag = true;
      later(ms * 0.7, () => {
        wag = false;
        stirSnow("puff", seatMiddle(), 0.6);
      });
    }
    if (kind === "blob") later(ms * 0.2, () => stirSnow("puff", seatMiddle(), 0.4));
    later(ms, () => {
      act = null;
      if (kind === "hedgehog") pose = null;
    });
  }

  // Hit by a snowball while sitting: it reacts the way it does to a click.
  $effect(() =>
    setPetTarget({
      rect: () => (mode === "seat" && seat ? seat.getBoundingClientRect() : null),
      bonk: () => {
        blink = true;
        later(160, () => (blink = false));
        react();
      },
    }),
  );

  // ── Grab, carry and let go ──
  let press: { sx: number; sy: number; ox: number; oy: number; moved: boolean } | null = null;
  let pointer = { x: 0, y: 0 };
  let samples: Sample[] = [];
  let body: Body = { x: 0, y: 0, vx: 0, vy: 0, angle: 0, spin: 0 };
  let phase: Phase = "steady";
  let phaseAt = 0;
  let anchor = { x: 0, y: 0 };
  let seatMovedAt = 0;
  let from = { x: 0, y: 0 };
  let raf = 0;
  let last = 0;
  let puffClock = 0;
  let blowClock = 0;
  let smokeId = 0;

  const bounds = () => ({ width: window.innerWidth, height: window.innerHeight, w: base.w, h: base.h });

  function down(event: PointerEvent) {
    if (event.button !== 0) return;
    event.preventDefault();
    const box = mode === "seat" ? seat.getBoundingClientRect() : { left: pos.x, top: pos.y };
    press = {
      sx: event.clientX,
      sy: event.clientY,
      ox: event.clientX - box.left,
      oy: event.clientY - box.top,
      // Caught out of the air: it is already held.
      moved: mode !== "seat",
    };
    pointer = { x: event.clientX, y: event.clientY };
    samples = [{ t: performance.now(), ...pointer }];
    if (mode !== "seat") hold(pos.x, pos.y);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }

  function hold(x: number, y: number) {
    act = null;
    mode = "held";
    pose = kind === "hedgehog" ? "ball" : kind === "blob" ? "stretch" : null;
    body = { ...body, x, y, vx: 0, vy: 0 };
    pos = { x, y, angle: body.angle };
    throttle = 0;
    wake();
  }

  function move(event: PointerEvent) {
    if (!press) return;
    pointer = { x: event.clientX, y: event.clientY };
    if (!press.moved) {
      if (Math.hypot(pointer.x - press.sx, pointer.y - press.sy) < DRAG_START_PX) return;
      press.moved = true;
      const box = seat.getBoundingClientRect();
      body.angle = 0;
      body.spin = 0;
      hold(box.left, box.top);
    }
    const now = performance.now();
    samples = trimSamples([...samples, { t: now, ...pointer }], now);
  }

  function up() {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", up);
    if (!press) return;
    const { moved } = press;
    press = null;
    if (!moved) return react();
    if (reduced) return land(false);

    // Let go: the jets fire at once. Whatever speed it had is caught by the
    // jets, so it drifts a little, wobbles, and holds still.
    const now = performance.now();
    const v = velocityFrom(samples, now);
    body = {
      x: pos.x,
      y: pos.y,
      vx: v.x * 0.35,
      vy: v.y * 0.35,
      angle: normalizeAngle(body.angle),
      spin: Math.max(-320, Math.min(320, v.x * 0.12)),
    };
    anchor = keepInside({ x: body.x + body.vx * 0.15, y: body.y + body.vy * 0.15 - 6 }, bounds());
    mode = "air";
    phase = "steady";
    phaseAt = now;
    throttle = 1.6;
    pose = null;
    for (let i = 0; i < 6; i++) puff(1.4);
    wake();
  }

  function wake() {
    if (raf) return;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  }

  function frame(now: number) {
    raf = 0;
    const dt = Math.min(0.033, (now - last) / 1000);
    last = now;
    if (mode === "held") carry(now, dt);
    else if (mode === "air") fly(now, dt);
    drift(dt);
    if (mode === "held" || mode === "air" || smoke.length) raf = requestAnimationFrame(frame);
  }

  function carry(now: number, dt: number) {
    if (!press) return;
    // It dangles from where it is held and swings behind the pointer.
    const v = velocityFrom(samples, now);
    stepBalance(body, Math.max(-35, Math.min(35, v.x * 0.025)), dt);
    body.x = pointer.x - press.ox;
    body.y = pointer.y - press.oy;
    pos = { x: body.x, y: body.y, angle: body.angle };
  }

  function fly(now: number, dt: number) {
    const home = seat.getBoundingClientRect();
    const hover = { x: home.left, y: home.top - HOVER_GAP };
    let pull = { ax: 0, ay: 0 };
    let push = 1;
    let bob = Math.sin(now / 240) * 1.2;

    if (phase === "steady") {
      pull = stepToward(body, anchor, dt, 6);
      stepBalance(body, Math.max(-16, Math.min(16, body.vx * 0.03)), dt);
      if (now - phaseAt > STEADY_MS && Math.abs(body.angle) < 3 && Math.abs(body.spin) < 40) {
        phase = "home";
        phaseAt = now;
      }
    } else if (phase === "wait") {
      pull = stepToward(body, anchor, dt, 6);
      stepBalance(body, Math.max(-12, Math.min(12, body.vx * 0.03)), dt);
      if (now - seatMovedAt > SETTLE_MS) {
        phase = "home";
        phaseAt = now;
      }
    } else if (phase === "home") {
      // Leans into the way it is going, and straightens up as it arrives.
      pull = stepToward(body, hover, dt, 3.4, HOME_SPEED);
      stepBalance(body, Math.max(-14, Math.min(14, body.vx * 0.028)), dt);
      // Close enough: the slow way down takes it the rest of the way.
      if (Math.hypot(body.x - hover.x, body.y - hover.y) < 6 && Math.hypot(body.vx, body.vy) < 60) {
        phase = "descend";
        phaseAt = now;
        from = { x: body.x, y: body.y };
      }
    } else {
      // Straight down, slowly, easing off the jets as it touches down.
      const k = Math.min(1, (now - phaseAt) / DESCEND_MS);
      const e = easeInOut(k);
      body.x = from.x + (home.left - from.x) * e;
      body.y = from.y + (home.top - from.y) * e;
      stepBalance(body, 0, dt);
      push = 1 - 0.65 * k;
      bob *= 1 - k;
      // Close to the snow, the jets blow it aside.
      blowClock += dt;
      if (k > 0.3 && blowClock > 0.06) {
        blowClock = 0;
        const [left, right] = jets();
        stirSnow("blow", left.x, 0.35 + k * 0.6);
        stirSnow("blow", right.x, 0.35 + k * 0.6);
      }
      if (k >= 1) return land(true);
    }

    if (phase !== "descend") push = Math.max(0.7, Math.min(1.5, 1 - pull.ay / 2500 + Math.abs(pull.ax) / 5000));
    throttle += (push - throttle) * Math.min(1, dt * 8);
    flicker = Math.floor(now / 60) % 3;
    pos = { x: body.x, y: body.y + bob, angle: body.angle };

    puffClock += dt * throttle;
    if (puffClock > 0.07) {
      puffClock = 0;
      puff(throttle);
    }
  }

  /**
   * The seat is moving (the box under it grows or shrinks). The pet takes off
   * and hovers where it was, keeping its balance, and comes down once the
   * seat has stayed put for a moment.
   */
  export function seatMoved() {
    if (reduced) return;
    const now = performance.now();
    seatMovedAt = now;
    if (mode === "seat") {
      const box = seat.getBoundingClientRect();
      act = null;
      body = { x: box.left, y: box.top, vx: 0, vy: -60, angle: 0, spin: (Math.random() - 0.5) * 120 };
      pos = { x: box.left, y: box.top, angle: 0 };
      anchor = { x: box.left, y: box.top - 14 };
      mode = "air";
      phase = "wait";
      phaseAt = now;
      throttle = 1.5;
      for (let i = 0; i < 4; i++) puff(1.3);
      wake();
    } else if (mode === "air" && (phase === "home" || phase === "descend")) {
      // On its way down when the seat moved again: hold here and wait.
      phase = "wait";
      anchor = { x: body.x, y: body.y };
    }
  }

  /** Where the two jets are, in the window, following its lean. */
  function jets() {
    const cx = pos.x + base.w / 2;
    const cy = pos.y + base.h / 2;
    const r = (pos.angle * Math.PI) / 180;
    return [-0.24, 0.24].map((side) => {
      const lx = side * base.w;
      const ly = base.h / 2 + 4 + 8 * throttle;
      return { x: cx + lx * Math.cos(r) - ly * Math.sin(r), y: cy + lx * Math.sin(r) + ly * Math.cos(r) };
    });
  }

  /** A little exhaust smoke from each jet. */
  function puff(strength: number) {
    if (reduced) return;
    const made = jets().map((jet) => ({
      id: smokeId++,
      x: jet.x + (Math.random() - 0.5) * 4,
      y: jet.y,
      size: 3 + Math.round(Math.random() * strength * 2),
      age: 0,
    }));
    smoke = [...smoke, ...made].slice(-40);
  }

  function drift(dt: number) {
    if (!smoke.length) return;
    smoke = smoke
      .map((s) => ({ ...s, age: s.age + dt, y: s.y + 40 * dt, x: s.x + Math.sin(s.id + s.age * 4) * 10 * dt }))
      .filter((s) => s.age < 0.6);
  }

  function land(landed: boolean) {
    mode = "seat";
    throttle = 0;
    pose = null;
    if (!landed || reduced) return;
    stirSnow("puff", seatMiddle(), 0.7);
    act = "land";
    if (kind === "blob") pose = "splat";
    later(280, () => {
      act = null;
      if (kind === "blob") pose = null;
    });
  }

  // Pieces of the packet when it breaks apart: where each one flies.
  const PIECES = [
    { clip: "inset(0 50% 50% 0)", dx: -10, dy: -12, r: -25 },
    { clip: "inset(0 0 50% 50%)", dx: 11, dy: -13, r: 30 },
    { clip: "inset(50% 50% 0 0)", dx: -12, dy: 3, r: 20 },
    { clip: "inset(50% 0 0 50%)", dx: 11, dy: 5, r: -20 },
  ];

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  onDestroy(() => {
    cancelAnimationFrame(raf);
    for (const id of timers) clearTimeout(id);
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", up);
  });
</script>

<div
  bind:this={seat}
  class="pet-seat {className}"
  class:clip={act === "dive"}
  style="width:{base.w}px;height:{base.h}px;margin-bottom:{lift}px;{style}"
>
  {#if mode === "seat"}
    <div
      class="pet-body"
      data-act={act}
      role="presentation"
      onpointerdown={down}
      style="--dur:{act ? REACTION[kind].ms : 0}ms"
    >
      {#if act === "split"}
        {#each PIECES as piece (piece.clip)}
          <Sprite
            {sprite}
            class="pet-piece absolute bottom-0 left-1/2"
            style="clip-path:{piece.clip};--dx:{piece.dx}px;--dy:{piece.dy}px;--r:{piece.r}deg"
          />
        {/each}
      {:else}
        <Sprite {sprite} class="absolute bottom-0 left-1/2 -translate-x-1/2" />
      {/if}
    </div>
  {/if}
</div>

{#if mode !== "seat"}
  <div
    use:portal
    class="pet-free"
    class:held={mode === "held"}
    role="presentation"
    aria-hidden="true"
    onpointerdown={down}
    style="width:{base.w}px;height:{base.h}px;transform:translate3d({pos.x}px,{pos.y}px,0) rotate({pos.angle}deg)"
  >
    {#if mode === "air"}
      {#each [0.26, 0.74] as at, i (at)}
        <span class="flame" style="left:{at * 100}%;transform:translateX(-50%) scaleY({throttle * (0.85 + ((flicker + i) % 3) * 0.08)})">
          <Sprite sprite={flameSprites[(flicker + i) % 3]} />
        </span>
      {/each}
    {/if}
    <Sprite {sprite} class="absolute bottom-0 left-1/2 -translate-x-1/2" />
  </div>
{/if}

{#if smoke.length}
  <div use:portal class="pet-smoke" aria-hidden="true">
    {#each smoke as s (s.id)}
      <span
        style="left:{s.x}px;top:{s.y}px;width:{s.size}px;height:{s.size}px;opacity:{0.55 * (1 - s.age / 0.6)};transform:translate(-50%,-50%) scale({1 + s.age * 1.6})"
      ></span>
    {/each}
  </div>
{/if}

<style>
  .pet-seat {
    pointer-events: none;
    transition: margin-bottom 160ms ease-out;
  }
  /* The mole dives into the snow: hide what goes below its seat. */
  .pet-seat.clip {
    clip-path: inset(-200px -200px 0 -200px);
  }
  .pet-body,
  .pet-free {
    pointer-events: auto;
    cursor: grab;
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
  }
  .pet-body {
    position: absolute;
    inset: 0;
    transform-origin: 50% 100%;
  }
  .pet-free {
    position: fixed;
    left: 0;
    top: 0;
    z-index: 60;
    transform-origin: 50% 50%;
    will-change: transform;
  }
  .pet-free.held {
    cursor: grabbing;
    transform-origin: 50% 15%;
  }
  .flame {
    position: absolute;
    top: calc(100% - 2px);
    transform-origin: 50% 0;
  }
  .pet-smoke {
    position: fixed;
    inset: 0;
    z-index: 59;
    pointer-events: none;
  }
  .pet-smoke span {
    position: absolute;
    background: #d9d9d9;
  }

  .pet-body[data-act="hop"] {
    animation: pet-hop var(--dur) cubic-bezier(0.3, 0.7, 0.4, 1);
  }
  .pet-body[data-act="pounce"] {
    animation: pet-pounce var(--dur) cubic-bezier(0.35, 0, 0.25, 1);
    transform-origin: 50% 100%;
  }
  .pet-body[data-act="curl"] {
    animation: pet-curl var(--dur) cubic-bezier(0.45, 0, 0.3, 1);
    transform-origin: 50% 55%;
  }
  .pet-body[data-act="dive"] {
    animation: pet-dive var(--dur) cubic-bezier(0.4, 0, 0.3, 1);
  }
  .pet-body[data-act="boing"] {
    animation: pet-boing var(--dur) ease-out;
  }
  .pet-body[data-act="land"] {
    animation: pet-land 280ms cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .pet-body[data-act="split"] :global(.pet-piece) {
    translate: -50% 0;
    animation: pet-split var(--dur) cubic-bezier(0.45, 0, 0.3, 1);
  }

  @keyframes pet-hop {
    0%, 100% { transform: translateY(0); }
    30% { transform: translateY(-14px); }
    55% { transform: translateY(0) scale(1.08, 0.92); }
    75% { transform: translateY(-6px); }
  }
  @keyframes pet-pounce {
    0%, 100% { transform: translate(0, 0) rotate(0) scale(1, 1); }
    30% { transform: translate(1px, 0) rotate(0) scale(1.1, 0.84); }
    55% { transform: translate(-5px, -16px) rotate(-10deg) scale(0.94, 1.08); }
    72% { transform: translate(0, 0) rotate(0) scale(1.12, 0.88); }
    86% { transform: translate(0, -2px) scale(0.98, 1.02); }
  }
  @keyframes pet-curl {
    0% { transform: rotate(0) scale(1); }
    20% { transform: rotate(0) scale(0.92, 1.05); }
    80% { transform: rotate(360deg); }
    100% { transform: rotate(360deg); }
  }
  @keyframes pet-dive {
    0%, 100% { transform: translateY(0); }
    12% { transform: translateY(-5px); }
    35%, 60% { transform: translateY(105%); }
    82% { transform: translateY(-8%); }
  }
  @keyframes pet-boing {
    0%, 100% { transform: scale(1, 1); }
    20% { transform: scale(1.28, 0.68); }
    45% { transform: scale(0.84, 1.22) translateY(-7px); }
    70% { transform: scale(1.08, 0.94); }
  }
  @keyframes pet-land {
    0% { transform: scale(1.16, 0.84); }
    100% { transform: scale(1, 1); }
  }
  @keyframes pet-split {
    0%, 100% { transform: translate(0, 0) rotate(0); }
    35%, 60% { transform: translate(var(--dx), var(--dy)) rotate(var(--r)); }
  }

  @media (prefers-reduced-motion: reduce) {
    .pet-body[data-act] {
      animation: none !important;
    }
  }
</style>
