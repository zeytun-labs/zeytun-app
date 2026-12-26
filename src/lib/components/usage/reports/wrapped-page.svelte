<script lang="ts">
  import { onMount } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowLeft02Icon, ArrowRight02Icon, Cancel01Icon, ChartColumnIcon, Share08Icon } from "@hugeicons/core-free-icons";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { coreGetUsageDetail } from "$lib/core/api";
  import { ALL_NAMES, periodBefore, periodName, periodSpan, wrappedCards, type Names, type Period } from "$lib/core/reports";
  import type { UsageDetail } from "$lib/core/types";
  import { canCompare } from "$lib/core/usage-month";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { usageView as view } from "../view.svelte";
  import CardCanvas from "./card-canvas.svelte";
  import { prepare, SHAPES, type Icons } from "./draw-card";
  import Share from "./share.svelte";

  let { period }: { period: Period } = $props();

  const now = new Date();
  const name = $derived(`Your ${periodName(period, now)}`);
  let detail = $state.raw<UsageDetail | null>(null);
  let failed = $state(false);
  let index = $state(0);
  let sharing = $state(false);

  $effect(() => {
    let cancelled = false;
    detail = null;
    failed = false;
    index = 0;
    sharing = false;
    coreGetUsageDetail(periodSpan(period), periodSpan(periodBefore(period))).then(
      (next) => !cancelled && (detail = next),
      (error) => {
        console.error("Failed to read usage:", error);
        if (!cancelled) failed = true;
      },
    );
    return () => (cancelled = true);
  });

  const make = (names: Names) =>
    detail
      ? wrappedCards(detail, period, {
          profile: profileStore.profile,
          now,
          comparable: canCompare(detail.first_ts, periodSpan(periodBefore(period))),
          names,
        })
      : [];
  const cards = $derived(make(ALL_NAMES));

  let icons = $state.raw<Icons | null>(null);
  $effect(() => {
    let cancelled = false;
    void prepare(cards).then((next) => !cancelled && (icons = next));
    return () => (cancelled = true);
  });

  let room = $state({ width: 0, height: 0 });
  // Room for the two arrows and a good part of the cards beside it, and for the
  // outline above and below.
  const width = $derived(
    Math.max(0, Math.min((Math.min(room.height - 2, 640) / SHAPES.story.height) * SHAPES.story.width, room.width * 0.4)),
  );
  const SMALL = 0.8;
  const step = $derived(width / 2 + 62 + (width * SMALL) / 2);

  // Everything around the card goes first, so only the card is left to move.
  const AROUND_MS = 130;
  let clearing = $state(false);
  let from = $state.raw<DOMRect | undefined>();
  let shown = $state<HTMLElement | null>(null);
  function share() {
    if (clearing) return;
    clearing = true;
    setTimeout(
      () => {
        clearing = false;
        from = shown?.getBoundingClientRect();
        sharing = true;
      },
      prefersReducedMotion.current ? 0 : AROUND_MS,
    );
  }

  /** The cards beside the shown one appear; that one is already there. */
  function appear(node: HTMLElement, aside: boolean) {
    if (aside && !prefersReducedMotion.current) {
      node.animate([{ opacity: 0 }, {}], { duration: 300, easing: "ease-out" });
    }
  }

  const go = (by: number) => (index = Math.max(0, Math.min(cards.length - 1, index + by)));
  onMount(() => {
    const onKey = (event: KeyboardEvent) => {
      if (sharing || event.defaultPrevented) return;
      if (event.key === "ArrowRight") go(1);
      else if (event.key === "ArrowLeft") go(-1);
      else if (event.key === "Escape") view.openReport(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
</script>

{#if sharing && cards.length > 0}
  <Share
    title="Share {name.replace('Your', 'your')}"
    {make}
    current={cards[index].id}
    {from}
    onclose={() => (sharing = false)}
  />
{:else}
  <HomeCard label={name} class="h-full min-h-0 overflow-hidden">
    <div
      class="settle-in flex shrink-0 items-center gap-2.5 px-6 pt-5 pb-3 transition-opacity {clearing ? 'opacity-0' : ''}"
      data-tauri-drag-region
    >
      <h1 class="me-auto text-xl font-semibold tracking-tight">{name}</h1>
      {#if cards.length > 0}
        <Button size="lg" onclick={share}>
          <HugeiconsIcon icon={Share08Icon} />
          Share
        </Button>
      {/if}
      <Button variant="secondary" size="icon-lg" aria-label="Close" onclick={() => view.openReport(null)}>
        <HugeiconsIcon icon={Cancel01Icon} />
      </Button>
    </div>
    <div
      class="relative mb-8 min-h-0 flex-1 overflow-hidden"
      bind:clientWidth={room.width}
      bind:clientHeight={room.height}
    >
      {#if cards.length > 0 && icons && width > 0}
        {#each cards as card, i (card.id)}
          {@const away = i - index}
          <!-- The next one waits outside, so it can slide in. -->
          {#if Math.abs(away) <= 2}
            <div
              class="absolute top-1/2 left-1/2 transition-[transform,opacity] duration-400 ease-out motion-reduce:transition-none {Math.abs(
                away,
              ) > 1
                ? 'pointer-events-none'
                : ''}"
              style:transform="translate(-50%, -50%) translateX({away * step}px) scale({away === 0 ? 1 : SMALL})"
              style:opacity={away === 0 ? 1 : Math.abs(away) === 1 && !clearing ? 0.35 : 0}
              style:transition-duration={clearing ? `${AROUND_MS}ms` : null}
              use:appear={away !== 0}
              aria-hidden={away !== 0}
            >
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <div
                {@attach (node) => {
                  if (away === 0) shown = node;
                }}
                onclick={() => away !== 0 && go(away)}
              >
                <CardCanvas {card} {icons} {width} progress={{ index: i, count: cards.length }} />
              </div>
            </div>
          {/if}
        {/each}
        {#each [-1, 1] as by (by)}
          <Button
            variant="secondary"
            size="icon-lg"
            class="settle-in absolute top-1/2 left-1/2 z-10 transition-opacity {clearing ? 'opacity-0!' : ''}"
            style="transform: translate(-50%, -50%) translateX({by * (width / 2 + 31)}px)"
            disabled={by < 0 ? index === 0 : index === cards.length - 1}
            aria-label={by < 0 ? "Card before" : "Next card"}
            onclick={() => go(by)}
          >
            <HugeiconsIcon icon={by < 0 ? ArrowLeft02Icon : ArrowRight02Icon} />
          </Button>
        {/each}
      {:else if failed || (detail && cards.length === 0)}
        <div class="flex h-full flex-col">
          <Nothing
            icon={ChartColumnIcon}
            title={failed ? "Couldn't read your usage" : "Nothing was used"}
            action="Back"
            onclick={() => view.openReport(null)}
          />
        </div>
      {:else}
        <div class="flex h-full items-center justify-center"><Spinner class="text-muted-foreground size-5" /></div>
      {/if}
    </div>
  </HomeCard>
{/if}
