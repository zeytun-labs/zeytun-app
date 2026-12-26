<script lang="ts">
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { onMount } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Download04Icon } from "@hugeicons/core-free-icons";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import { WELL } from "$lib/components/servers/look";
  import Mark from "$lib/components/servers/mark.svelte";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Switch } from "$lib/components/ui/switch";
  import * as Tabs from "$lib/components/ui/tabs";
  import { shareCopyImage, shareSaveImage } from "$lib/core/api";
  import { cardName, type Card, type Names } from "$lib/core/reports";
  import { platform } from "$lib/platform";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { appToast } from "$lib/toast";
  import CardCanvas from "./card-canvas.svelte";
  import { cardImage, prepare, SHAPES, type Icons, type Shape } from "./draw-card";

  let {
    title,
    make,
    current = null,
    withSites = true,
    from,
    onclose,
  }: {
    title: string;
    /** Builds the cards with only the names that may be shown. */
    make: (names: Names) => Card[];
    /** The card someone was looking at. */
    current?: Card["id"] | null;
    /** Whether a site name can be on a card at all. */
    withSites?: boolean;
    /** Where that card was on the page. The panel then opens beside it. */
    from?: DOMRect;
    onclose: () => void;
  } = $props();

  let names = $state<Names>({ apps: true, sites: !settingsStore.settings.hideSitesWhenSharing });
  let shape = $state<Shape>("story");
  type Which = "summary" | "current" | "all";
  // svelte-ignore state_referenced_locally
  let which = $state<Which>(current ? "current" : "summary");
  let busy = $state(false);
  let copied = $state(false);
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;

  const cards = $derived(make(names));
  const summary = $derived(cards[cards.length - 1]);
  const other = $derived(
    current && current !== summary.id ? cards.find((card) => card.id === current) : undefined,
  );
  const picked = $derived(which === "current" && other ? other : summary);
  const choices = $derived(
    [
      { id: "summary" as Which, label: "Summary", hint: "Everything on one card", show: true },
      { id: "current" as Which, label: "The card you were on", hint: other ? cardName(other) : "", show: !!other },
      { id: "all" as Which, label: "All cards", hint: `${cards.length} images`, show: true },
    ].filter((choice) => choice.show),
  );

  let icons = $state.raw<Icons>(new Map());
  $effect(() => {
    let cancelled = false;
    void prepare(cards).then((next) => !cancelled && (icons = next));
    return () => (cancelled = true);
  });

  let room = $state({ width: 0, height: 0 });
  const width = $derived.by(() => {
    const { width, height } = SHAPES[shape];
    return Math.max(0, Math.min(room.width, (room.height / height) * width, 640));
  });

  // Opening from a card: it glides to its new place while the panel makes room.
  const MOVE_MS = 380;
  const MOVE_EASING = "cubic-bezier(0.32, 0.72, 0, 1)";
  // svelte-ignore state_referenced_locally
  const glides = from !== undefined && !prefersReducedMotion.current;
  let open = $state(!glides);
  let moving = $state(glides);
  let image = $state<HTMLElement | null>(null);

  /** The transform that puts the image back on the card it came from. */
  function origin() {
    if (!image || !from) return "none";
    const at = image.getBoundingClientRect();
    const down = from.top + from.height / 2 - (at.top + at.height / 2);
    return `translateY(${down}px) scale(${from.height / at.height})`;
  }

  const options = { duration: MOVE_MS, easing: MOVE_EASING } as const;
  let started = false;
  $effect(() => {
    if (!glides || started || !image) return;
    started = true;
    image.animate([{ transform: origin() }, { transform: "none" }], options).finished.then(
      () => (moving = false),
      () => {},
    );
    requestAnimationFrame(() => (open = true));
  });

  let closing = false;
  async function close() {
    if (!glides || !image) return onclose();
    if (closing) return;
    closing = true;
    moving = true;
    open = false;
    const same = picked.id === current && shape === "story";
    const back = image.animate(
      same ? { transform: origin() } : { opacity: 0, transform: "scale(0.96)" },
      { ...options, fill: "forwards" },
    );
    await back.finished.catch(() => {});
    onclose();
  }

  const app = $derived(cards.find((card) => card.id === "app" || card.id === "night")?.rows?.[0]);
  const TITLES = { macos: "Show in Finder", windows: "Show in folder", linux: "Show in folder" };

  async function run(what: string, action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await action();
    } catch (error) {
      appToast.error(error, { title: what });
    } finally {
      busy = false;
    }
  }

  const copy = () =>
    run("Couldn't copy the image", async () => {
      await shareCopyImage(await cardImage(picked, shape));
      // Said in the button: a toast would lie over "Save image".
      copied = true;
      clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => (copied = false), 2000);
    });

  const save = () =>
    run("Couldn't save the image", async () => {
      const list = which === "all" ? cards : [picked];
      let path = "";
      for (const [i, card] of list.entries()) {
        const name = `Zeytun ${card.period}${list.length > 1 ? ` ${i + 1}` : ""}`;
        path = await shareSaveImage(name, await cardImage(card, shape));
      }
      appToast.success(list.length > 1 ? `${list.length} images saved in Downloads` : "Saved in Downloads", {
        action: { label: TITLES[platform], onClick: () => void revealItemInDir(path).catch(() => {}) },
      });
    });

  onMount(() => {
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && !event.defaultPrevented && void close();
    window.addEventListener("keydown", onKey);
    return () => {
      clearTimeout(copiedTimer);
      window.removeEventListener("keydown", onKey);
    };
  });
</script>

{#snippet toggle(key: keyof Names, label: string, hint: string)}
  <label class="flex items-center gap-4 text-[13px]">
    <span class="min-w-0 flex-1">
      <span class="block font-medium">{label}</span>
      <span class="text-muted-foreground block text-xs">{hint}</span>
    </span>
    <Switch bind:checked={names[key]} />
  </label>
{/snippet}

<div class="flex h-full min-h-0" data-tauri-drag-region>
  <HomeCard label="The image" class="h-full min-h-0 flex-1 overflow-hidden p-8">
    <div
      class="flex min-h-0 flex-1 items-center justify-center"
      bind:clientWidth={room.width}
      bind:clientHeight={room.height}
    >
      {#if width > 0}<div bind:this={image}><CardCanvas card={picked} {shape} {icons} {width} /></div>{/if}
    </div>
  </HomeCard>
  <!-- Only its width changes; what is in it keeps its size and is uncovered. -->
  <div
    class="h-full shrink-0 transition-[width,opacity] {moving ? 'overflow-hidden' : ''}"
    style:--panel="calc(clamp(20rem, 34vw, 24.5rem) + 0.75rem)"
    style:width={open ? "var(--panel)" : "0px"}
    style:opacity={open ? 1 : 0}
    style:transition-duration="{MOVE_MS}ms"
    style:transition-timing-function={MOVE_EASING}
  >
    <div class="h-full w-(--panel) ps-3">
      <Panel {title} subtitle="You choose what the image shows" onclose={close}>
        {#if cards.length > 1}
          <div>
            <h3 class="mb-2.5 text-[13px] font-medium">Card</h3>
            <div use:slidingChoices class={WELL} role="radiogroup" aria-label="Card">
              {#each choices as choice (choice.id)}
                <button
                  type="button"
                  role="radio"
                  aria-checked={which === choice.id}
                  onclick={() => (which = choice.id)}
                  class="focus-visible:ring-ring flex h-13 w-full items-center gap-3 rounded-2xl px-3.5 text-start text-[13px] outline-none focus-visible:ring-2"
                  data-item
                  data-active={which === choice.id || undefined}
                >
                  <span class="min-w-0 flex-1">
                    <span class="block truncate font-medium">{choice.label}</span>
                    <span class="text-muted-foreground block truncate text-xs">{choice.hint}</span>
                  </span>
                  <Mark on={which === choice.id} />
                </button>
              {/each}
            </div>
          </div>
        {/if}
        <div>
          <h3 class="mb-2.5 text-[13px] font-medium">Shape</h3>
          <Tabs.Root bind:value={shape}>
            <Tabs.List class="h-8.5!" aria-label="Shape">
              <Tabs.Trigger value="story" class="px-3 text-xs">Story</Tabs.Trigger>
              <Tabs.Trigger value="square" class="px-3 text-xs">Square</Tabs.Trigger>
              <Tabs.Trigger value="wide" class="px-3 text-xs">Wide</Tabs.Trigger>
            </Tabs.List>
          </Tabs.Root>
        </div>
        {@render toggle("apps", "Show app names", names.apps && app ? "Your top apps can be on it" : "No app is on it")}
        {#if withSites}
          {@render toggle("sites", "Show site and group names", names.sites ? "Others can read them" : "They stay with you")}
        {/if}
        {#snippet footer()}
          {#if which !== "all"}
            <Button size="lg" disabled={busy} onclick={copy}>
              <CopyMark {copied} label="Copy image" iconClass="" />
            </Button>
          {/if}
          <Button variant={which === "all" ? "default" : "secondary"} size="lg" disabled={busy} onclick={save}>
            <HugeiconsIcon icon={Download04Icon} />
            {which === "all" ? `Save ${cards.length} images` : "Save image"}
          </Button>
        {/snippet}
      </Panel>
    </div>
  </div>
</div>
