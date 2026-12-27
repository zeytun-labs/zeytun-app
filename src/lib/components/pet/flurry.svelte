<script lang="ts">
  // Snow falling in the background of the card, behind its content. Flakes
  // that come down on the box land there and add to the snow; the rest fade
  // away very gently below the top of the box.
  import { onDestroy, onMount } from "svelte";
  import { stirSnow } from "./snow-bus";
  import { winter } from "./winter";

  let canvas: HTMLCanvasElement;
  let ctx: CanvasRenderingContext2D | null = null;
  let size = { w: 0, h: 0 };
  type Flake = { x: number; y: number; r: number; speed: number; sway: number; phase: number; alpha: number };
  let flakes: Flake[] = [];
  let raf = 0;
  let last = 0;

  const COUNT_PER_10K_PX = 1.1;
  /** About 30 frames a second is plenty for drifting snow. */
  const FRAME_MS = 33;

  function spawn(top = false): Flake {
    return {
      x: Math.random() * size.w,
      y: top ? -4 : Math.random() * size.h,
      r: 0.7 + Math.random() * 1.1,
      speed: 14 + Math.random() * 22,
      sway: 6 + Math.random() * 10,
      phase: Math.random() * Math.PI * 2,
      alpha: 0.35 + Math.random() * 0.5,
    };
  }

  function resize() {
    const box = canvas.parentElement!.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    size = { w: box.width, h: box.height };
    canvas.width = Math.round(box.width * dpr);
    canvas.height = Math.round(box.height * dpr);
    ctx = canvas.getContext("2d");
    ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
    const want = Math.round(((box.width * box.height) / 10_000) * COUNT_PER_10K_PX);
    while (flakes.length < want) flakes.push(spawn());
    flakes.length = want;
  }

  function frame(now: number) {
    raf = requestAnimationFrame(frame);
    if (document.hidden || now - last < FRAME_MS) return;
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    if (!ctx) return;
    const card = canvas.getBoundingClientRect();
    const box = winter.anchor?.getBoundingClientRect();
    const field = winter.field;
    const dark = document.documentElement.classList.contains("dark");
    // Below the top of the box, flakes fade out over most of what is left.
    const fadeFrom = box ? box.top - card.top : size.h;
    const fadeOver = Math.max(60, (size.h - fadeFrom) * 0.85);
    ctx.clearRect(0, 0, size.w, size.h);
    ctx.fillStyle = dark ? "#F2F2F2" : "#B9C4CC";
    for (let i = 0; i < flakes.length; i++) {
      const f = flakes[i];
      f.y += f.speed * dt;
      f.phase += dt * 1.3;
      const x = f.x + Math.sin(f.phase) * f.sway;
      // Landing on the snow on the box.
      if (box && field) {
        const cx = card.left + x;
        const local = cx - box.left;
        if (local >= 0 && local <= box.width) {
          const top = box.top + 2 - field.depthAt(local) - card.top;
          if (f.y >= top && f.y - f.speed * dt < top + 2) {
            stirSnow("dust", cx, 4);
            flakes[i] = spawn(true);
            continue;
          }
        }
      }
      const below = Math.max(0, f.y - fadeFrom) / fadeOver;
      // Smooth at both ends, so there is no line where the fading starts.
      const fade = below >= 1 ? 0 : 1 - below * below * (3 - 2 * below);
      if (f.y > size.h + 4 || fade <= 0) {
        flakes[i] = spawn(true);
        continue;
      }
      ctx.globalAlpha = f.alpha * fade;
      ctx.beginPath();
      ctx.arc(x, f.y, f.r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.globalAlpha = 1;
  }

  let observer: ResizeObserver;
  onMount(() => {
    observer = new ResizeObserver(resize);
    observer.observe(canvas.parentElement!);
    resize();
    last = performance.now();
    raf = requestAnimationFrame(frame);
  });

  onDestroy(() => {
    cancelAnimationFrame(raf);
    observer?.disconnect();
  });
</script>

<canvas bind:this={canvas} class="pointer-events-none absolute inset-0 -z-10 size-full" aria-hidden="true"></canvas>
