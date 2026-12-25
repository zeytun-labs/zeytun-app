<script lang="ts">
  // The big button, Direct, Block, and what happens without an answer.
  import type { Snippet } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowDown01Icon } from "@hugeicons/core-free-icons";
  import Dot from "$lib/components/rules/dot.svelte";
  import { placeName } from "$lib/components/rules/places";
  import { secondsLeft, timeoutText } from "$lib/core/connection-ask";

  let {
    main,
    mainHint,
    /** Under Direct and Block, when they are about several apps. */
    others,
    last,
    timeoutMs,
    expiresAt,
    onanswer,
    onchoose,
    aside,
  }: {
    main: string;
    mainHint: string;
    others?: string;
    last: string;
    timeoutMs: number;
    expiresAt: number;
    onanswer: (to: string) => void;
    onchoose: () => void;
    aside?: Snippet;
  } = $props();

  let now = $state(Date.now());
  $effect(() => {
    now = Date.now();
    void expiresAt;
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  const seconds = $derived(secondsLeft(expiresAt, now));
  const part = $derived(Math.min(1, Math.max(0, (expiresAt - now) / timeoutMs)));
  const RING = "focus-visible:ring-ring outline-none focus-visible:ring-2 focus-visible:ring-offset-2 ring-offset-card";
</script>

{#snippet other(to: string, title: string, hint: string)}
  <button
    type="button"
    onclick={() => onanswer(to)}
    class="bg-muted hover:bg-muted/70 flex h-14 min-w-0 items-center gap-2.5 rounded-[18px] px-4 text-start transition-[background-color,scale] active:scale-[0.98] {RING}"
  >
    <Dot {to} />
    <span class="min-w-0">
      <span class="block text-[13px] leading-4.5 font-medium">{title}</span>
      <span class="text-muted-foreground block truncate text-xs">{hint}</span>
    </span>
  </button>
{/snippet}

<div class="flex flex-col gap-2.5">
  <div class="bg-primary text-primary-foreground flex h-15.5 items-center rounded-[20px]">
    <button
      type="button"
      onclick={() => onanswer(main)}
      class="hover:bg-primary-foreground/8 h-full min-w-0 flex-1 rounded-s-[20px] px-5 text-start transition-colors {RING}"
    >
      <span class="block truncate text-[15px] leading-5 font-semibold">Use {placeName(main)}</span>
      <span class="block truncate text-xs opacity-80">{mainHint}</span>
    </button>
    <span aria-hidden="true" class="bg-primary-foreground/25 h-7 w-px"></span>
    <button
      type="button"
      aria-label="Choose another group"
      onclick={onchoose}
      class="hover:bg-primary-foreground/8 flex h-full w-13.5 items-center justify-center rounded-e-[20px] transition-colors {RING}"
    >
      <HugeiconsIcon icon={ArrowDown01Icon} class="size-4.5" />
    </button>
  </div>
  <div class="grid grid-cols-2 gap-2.5">
    {@render other("direct", "Direct", others ?? "Without the server")}
    {@render other("block", "Block", others ?? "No connection")}
  </div>
</div>

<div>
  <div aria-hidden="true" class="bg-muted h-1 overflow-hidden rounded-full">
    <div
      class="bg-chart-3 h-full origin-left rounded-full transition-transform duration-1000 ease-linear motion-reduce:transition-none"
      style:transform="scaleX({part})"
    ></div>
  </div>
  <div class="mt-2 flex min-h-5 items-center justify-between gap-3 text-xs">
    <span class="text-muted-foreground truncate tabular-nums">{timeoutText(last, placeName(last), seconds)}</span>
    {@render aside?.()}
  </div>
</div>
