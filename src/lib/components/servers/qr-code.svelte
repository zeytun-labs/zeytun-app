<script lang="ts">
  import { eyePath, LOGO_PATH, QUIET, type QrArt } from "$lib/core/qr";

  let { art, label }: { art: QrArt; label: string } = $props();

  const box = $derived(art.size + QUIET * 2);
</script>

<!-- Dark dots on a light plate in both themes: many scanners can't read the opposite. -->
<div
  role="img"
  aria-label={label}
  class="border-border dark:bg-primary dark:text-primary-foreground mx-auto aspect-square w-full max-w-80 overflow-hidden rounded-[28px] border bg-[#fcfdf8] text-[#14260a] dark:border-transparent"
>
  <svg viewBox="{-QUIET} {-QUIET} {box} {box}" class="block size-full" fill="currentColor">
    {#each art.rings as ring, i (i)}
      <path
        d={ring}
        stroke="currentColor"
        stroke-width=".48"
        stroke-linejoin="round"
        class="grow-out"
        style:animation-delay="{120 + (i / art.rings.length) * 480}ms"
      />
    {/each}
    {#each art.eyes as eye, i (i)}
      <path d={eyePath(eye.x, eye.y)} fill-rule="evenodd" class="grow-out" style:animation-delay="{420 + i * 90}ms" />
    {/each}
    <g transform="translate({art.logo.at} {art.logo.at}) scale({art.logo.size / 40})">
      <path d={LOGO_PATH} class="logo text-[#4c8a00] dark:text-inherit" fill="currentColor" />
    </g>
  </svg>
</div>

<style>
  .grow-out,
  .logo {
    transform-box: view-box;
    transform-origin: center;
    animation: grow-out 420ms cubic-bezier(0.22, 1, 0.36, 1) backwards;
  }
  .logo {
    transform-box: fill-box;
    animation-name: bloom;
    animation-duration: 620ms;
  }
  @keyframes grow-out {
    from {
      opacity: 0;
      transform: scale(0.82);
    }
  }
  @keyframes bloom {
    from {
      opacity: 0;
      transform: scale(0.3) rotate(-90deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .grow-out,
    .logo {
      animation: none;
    }
  }
</style>
