<script lang="ts" module>
  import { SvelteMap } from "svelte/reactivity";

  /** Countries already looked up, by address. */
  const countries = new SvelteMap<string, string | null>();
</script>

<script lang="ts">
  // The question itself. It only exists while something is waiting.
  import { enter } from "$lib/actions/enter";
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { untrack } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ArrowDown01Icon,
    ArrowRight01Icon,
    Cancel01Icon,
    GlobeIcon,
  } from "@hugeicons/core-free-icons";
  import Answers from "./answers.svelte";
  import PlaceList from "./place-list.svelte";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import { placeHint, placeName } from "$lib/components/rules/places";
  import { FIELD, WELL } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import * as Select from "$lib/components/ui/select";
  import { useLivePicks } from "$lib/composables/use-live-picks.svelte";
  import { ipCountry, type AskAnswer, type AskKeep, type PendingAsk } from "$lib/core/api";
  import {
    askingApps,
    countryOf,
    KEEPS,
    keepLabel,
    lastPlace,
    mainPlace,
    notNow,
    sitesText,
  } from "$lib/core/connection-ask";
  import { errorMessage } from "$lib/errors";
  import { platform } from "$lib/platform";
  import { profileStore } from "$lib/stores/profile.svelte";

  let {
    asks,
    onanswer,
  }: { asks: PendingAsk[]; onanswer: (answer: AskAnswer) => Promise<void> } = $props();

  /** A click meant for the question before this one must not answer it. */
  const SETTLE_MS = 450;
  /** Enough for a double click, when the user went there themselves. */
  const MOVED_MS = 200;

  const picks = useLivePicks();
  const apps = $derived(askingApps(asks));
  const last = $derived(lastPlace(profileStore.profile?.rules ?? []));

  let picked = $state<string | null>(null);
  let all = $state(false);
  let choosing = $state(false);
  let choice = $state("");
  let details = $state(false);
  let scope = $state<"app" | "site">("app");
  let keep = $state<AskKeep>("always");
  let busy = $state(false);
  let problem = $state("");

  const app = $derived(apps.find((item) => item.key === picked) ?? apps[0]);
  const ask = $derived(app.asks[0]);
  const showAll = $derived(all && apps.length > 1);
  const main = $derived(mainPlace(last));
  const oldest = $derived(showAll ? asks[0] : ask);
  const isAddress = $derived(ask.dest_host === ask.dest_ip);
  const siteLabel = $derived(isAddress ? "Only this address" : "Only this website");
  const country = $derived(countryOf(countries.get(ask.dest_ip ?? "") ?? null));

  const siteHint = $derived(
    [
      country?.name ?? (isAddress ? "An address without a name" : ""),
      app.sites.length > 1 ? `${app.sites.length - 1} more from this app` : "",
    ]
      .filter(Boolean)
      .join(", "),
  );

  const defaultKeep = (): AskKeep =>
    (profileStore.profile?.local_proxy.connection_ask?.remember_default ?? true) ? "always" : "restart";

  // Another question came up: start fresh, and wait a moment before taking
  // clicks. The website counts too, it can change while the app stays.
  const question = $derived(showAll ? "all" : `${app.key}\n${ask.dest_host}`);
  let settledAt = 0;
  let moved = false;
  $effect(() => {
    void question;
    settledAt = performance.now() + (moved ? MOVED_MS : SETTLE_MS);
    moved = false;
  });
  $effect(() => {
    void app.key;
    untrack(() => {
      scope = "app";
      keep = defaultKeep();
      details = false;
      choosing = false;
      problem = "";
    });
  });

  $effect(() => {
    const ip = ask.dest_ip;
    if (!ip || untrack(() => countries.has(ip))) return;
    void ipCountry(ip).then(
      (iso) => countries.set(ip, iso),
      () => countries.set(ip, null),
    );
  });

  async function send(answer: AskAnswer) {
    if (busy || performance.now() < settledAt) return;
    busy = true;
    problem = "";
    try {
      await onanswer(answer);
      choosing = false;
      picked = null;
    } catch (error) {
      problem = errorMessage(error);
    } finally {
      busy = false;
    }
  }

  const answer = (to: string) =>
    send({
      apps: showAll ? apps.map((item) => item.key) : [app.key],
      site: !showAll && scope === "site" ? ask.dest_host : null,
      to,
      keep,
    });

  /** Null shows all of them. */
  function show(key: string | null) {
    moved = true;
    picked = key;
    all = key === null;
  }

  function choose() {
    choice = main;
    choosing = true;
  }

  const useLabel = $derived(
    choice === "block" ? "Block" : `Use ${placeName(choice || main)}`,
  );
  const RADIUS = { macos: "rounded-[26px]", windows: "rounded-[10px]", linux: "rounded-[14px]" }[platform];
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape" && choosing && !event.defaultPrevented) choosing = false;
  }}
/>

{#snippet head(title: string, hint: string, icon: boolean)}
  <header class="flex items-center gap-3.5" data-tauri-drag-region>
    {#if icon}
      <span class="pointer-events-none flex size-12 shrink-0 items-center justify-center">
        <ProcessIcon name={app.name} path={app.path} class="size-11" />
      </span>
    {/if}
    <div class="pointer-events-none min-w-0">
      <h1 class="truncate text-xl leading-7 font-semibold tracking-tight">{title}</h1>
      <p class="text-muted-foreground truncate text-xs">{hint}</p>
    </div>
  </header>
{/snippet}

{#snippet fact(name: string, value: string)}
  <div class="flex gap-3">
    <dt class="text-muted-foreground shrink-0">{name}</dt>
    <dd class="min-w-0 flex-1 text-end wrap-anywhere select-text">{value}</dd>
  </div>
{/snippet}

{#snippet picker(label: string, text: string, value: string, items: { value: string; label: string }[], onpick: (value: string) => void)}
  <Select.Root type="single" {value} onValueChange={(next) => next && onpick(next)}>
    <Select.Trigger class="{FIELD} data-[size=default]:h-10" aria-label={label}>
      <span class="truncate">{text}</span>
    </Select.Trigger>
    <Select.Content>
      {#each items as item (item.value)}
        <Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
      {/each}
    </Select.Content>
  </Select.Root>
{/snippet}

<section
  aria-label="New connection"
  aria-busy={busy}
  class="bg-card text-card-foreground border-border overflow-hidden border shadow-[0_6px_14px_rgb(0_0_0/0.28)] {RADIUS}"
>
  {#if platform !== "macos"}
    <!-- The window has no title bar of its own. -->
    <div class="relative flex h-9 items-center px-6" data-tauri-drag-region>
      <span
        class="pointer-events-none text-xs {platform === 'linux'
          ? 'absolute inset-x-0 text-center font-medium'
          : 'text-muted-foreground'}">{platform === "linux" ? "New connection" : "Zeytun"}</span
      >
      <Button
        variant="ghost"
        size="icon-sm"
        class="absolute end-2"
        aria-label="Close"
        title="Not now. Goes the usual way, and asks again after a restart."
        onclick={() => send(notNow(apps, last))}
      >
        <HugeiconsIcon icon={Cancel01Icon} />
      </Button>
    </div>
  {/if}
  <div
    use:enter={{ key: `${question} ${choosing}`, y: 10 }}
    class="flex flex-col gap-4.5 p-6 transition-[opacity,translate] duration-150 motion-reduce:transition-none {platform ===
    'macos'
      ? ''
      : 'pt-3'} {busy ? '-translate-y-1.5 opacity-40' : ''}"
  >
    {#if choosing}
      {@render head(
        "Where should it go?",
        showAll ? `All ${apps.length} apps` : `${app.title}, ${scope === "site" ? ask.dest_host : sitesText(app.sites)}`,
        !showAll,
      )}
      <PlaceList value={choice} live={picks.live} onpick={(tag) => (choice = tag)} />
      <div class="grid grid-cols-2 gap-2.5">
        <Button variant="secondary" size="lg" onclick={() => (choosing = false)}>Back</Button>
        <Button
          variant={choice === "block" ? "destructive" : "default"}
          size="lg"
          class="min-w-0"
          onclick={() => answer(choice)}><span class="truncate">{useLabel}</span></Button
        >
      </div>
    {:else if showAll}
      {@render head(`${apps.length} apps are waiting`, "Answer one by one, or all at once.", false)}
      <ul use:slidingChoices class="{WELL} thin-scroll max-h-[17.5rem]">
        {#each apps as item (item.key)}
          <li>
            <button
              type="button"
              onclick={() => show(item.key)}
              data-item
              class="focus-visible:ring-ring flex h-14.5 w-full items-center gap-3 rounded-2xl px-3 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
            >
              <ProcessIcon name={item.name} path={item.path} class="size-7.5 shrink-0" />
              <span class="min-w-0 flex-1">
                <span class="block truncate text-[13px] font-medium">{item.title}</span>
                <span class="text-muted-foreground block truncate text-xs">{sitesText(item.sites)}</span>
              </span>
              <HugeiconsIcon icon={ArrowRight01Icon} class="text-muted-foreground size-4" />
            </button>
          </li>
        {/each}
      </ul>
      <Answers
        {main}
        mainHint="For all {apps.length} apps, {keepLabel(keep).toLowerCase()}"
        others="All {apps.length} apps"
        {last}
        timeoutMs={oldest.timeout_ms}
        expiresAt={oldest.expires_at_ms}
        onanswer={answer}
        onchoose={choose}
      />
    {:else}
      {@render head(
        `${app.title} wants to connect`,
        // A program without an app around it is easier to tell by its place.
        !app.bundle && platform !== "windows" && app.path ? app.path : "No rule covers this app yet.",
        true,
      )}
      <div class={WELL}>
        <button
          type="button"
          aria-expanded={details}
          onclick={() => (details = !details)}
          class="hover:bg-muted/40 focus-visible:ring-ring flex min-h-13.5 w-full items-center gap-3 rounded-2xl px-3 py-2 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
        >
          <span class="flex size-6.5 shrink-0 items-center justify-center text-[21px] leading-none">
            {#if country}
              <span role="img" aria-label={country.name}>{country.flag}</span>
            {:else}
              <HugeiconsIcon icon={GlobeIcon} class="text-muted-foreground size-5" />
            {/if}
          </span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13px] font-medium" title={ask.dest_host}>{ask.dest_host}</span>
            {#if siteHint}
              <span class="text-muted-foreground block truncate text-xs">{siteHint}</span>
            {/if}
          </span>
          <HugeiconsIcon
            icon={ArrowDown01Icon}
            class="text-muted-foreground size-4 transition-transform {details ? 'rotate-180' : ''}"
          />
        </button>
        {#if details}
          <dl use:enter class="thin-scroll max-h-44 space-y-2 px-3 py-3 text-xs">
            {#if ask.dest_ip && !isAddress}{@render fact("Address", ask.dest_ip)}{/if}
            {#if ask.dest_port}{@render fact("Port", ask.dest_port)}{/if}
            {#if app.path}{@render fact("App", app.bundle ?? app.path)}{/if}
            {#if app.sites.length > 1}{@render fact("Also", app.sites.slice(1).join(", "))}{/if}
          </dl>
        {/if}
      </div>
      <div>
        <h2 class="mb-2.5 text-[13px] font-medium">Remember for</h2>
        <div class="grid grid-cols-2 gap-2.5">
          {@render picker(
            "What to remember",
            scope === "app" ? `All of ${app.title}` : siteLabel,
            scope,
            [
              { value: "app", label: `All of ${app.title}` },
              { value: "site", label: siteLabel },
            ],
            (value) => (scope = value === "site" ? "site" : "app"),
          )}
          {@render picker("How long to remember", keepLabel(keep), keep, KEEPS, (value) => (keep = value as AskKeep))}
        </div>
        {#if scope === "site"}
          <p class="text-muted-foreground mt-2 text-xs">Counts for every app that opens it.</p>
        {/if}
      </div>
      <Answers
        {main}
        mainHint={placeHint(main, picks.live) || "Through the server"}
        {last}
        timeoutMs={oldest.timeout_ms}
        expiresAt={oldest.expires_at_ms}
        onanswer={answer}
        onchoose={choose}
      >
        {#snippet aside()}
          {#if apps.length > 1}
            <button
              type="button"
              onclick={() => show(null)}
              class="focus-visible:ring-ring shrink-0 rounded-md font-medium outline-none hover:underline focus-visible:ring-2"
              >{apps.length - 1} more waiting</button
            >
          {/if}
        {/snippet}
      </Answers>
    {/if}
    {#if problem}
      <p role="alert" class="text-destructive text-xs wrap-anywhere">That was not saved. {problem}</p>
    {/if}
  </div>
</section>
