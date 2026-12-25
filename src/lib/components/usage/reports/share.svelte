<script lang="ts">
  import { onMount } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Copy01Icon, Download04Icon, Tick02Icon } from "@hugeicons/core-free-icons";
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
    onclose,
  }: {
    title: string;
    /** Builds the cards with only the names that may be shown. */
    make: (names: Names) => Card[];
    /** The card someone was looking at. */
    current?: Card["id"] | null;
    /** Whether a site name can be on a card at all. */
    withSites?: boolean;
    onclose: () => void;
  } = $props();

  let names = $state<Names>({ apps: true, sites: !settingsStore.settings.hideSitesWhenSharing });
  let shape = $state<Shape>("story");
  type Which = "summary" | "current" | "all";
  let which = $state<Which>("summary");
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
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && !event.defaultPrevented && onclose();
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

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <HomeCard label="The image" class="h-full min-h-0 flex-1 overflow-hidden p-8">
    <div
      class="flex min-h-0 flex-1 items-center justify-center"
      bind:clientWidth={room.width}
      bind:clientHeight={room.height}
    >
      {#if width > 0}<CardCanvas card={picked} {shape} {icons} {width} />{/if}
    </div>
  </HomeCard>
  <div class="h-full w-[clamp(20rem,34vw,24.5rem)] shrink-0">
    <Panel {title} subtitle="You choose what the image shows" {onclose}>
      {#if cards.length > 1}
        <div>
          <h3 class="mb-2.5 text-[13px] font-medium">Card</h3>
          <div class={WELL} role="radiogroup" aria-label="Card">
            {#each choices as choice (choice.id)}
              <button
                type="button"
                role="radio"
                aria-checked={which === choice.id}
                onclick={() => (which = choice.id)}
                class="focus-visible:ring-ring flex h-13 w-full items-center gap-3 rounded-2xl px-3.5 text-start text-[13px] outline-none focus-visible:ring-2 {which ===
                choice.id
                  ? 'bg-primary-tint'
                  : 'hover:bg-muted/50'}"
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
            {#if copied}<HugeiconsIcon icon={Tick02Icon} />{:else}<HugeiconsIcon icon={Copy01Icon} />{/if}
            <span aria-live="polite">{copied ? "Copied" : "Copy image"}</span>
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
