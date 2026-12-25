<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ArrowUp02Icon,
    Cancel01Icon,
    Copy01Icon,
    Delete02Icon,
    File01Icon,
    PauseIcon,
    PlayIcon,
    Search01Icon,
    Tick02Icon,
  } from "@hugeicons/core-free-icons";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import { Button } from "$lib/components/ui/button";
  import * as Tabs from "$lib/components/ui/tabs";
  import {
    clockText,
    isError,
    isWarning,
    levelText,
    logsText,
    shownLogs,
    type LogKind,
    type LogLine,
  } from "$lib/core/logs";
  import { logsStore } from "$lib/stores/logs.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";
  import { rowWindow } from "$lib/utils/row-window";

  const ROW = 38;

  let kind = $state<LogKind>("all");
  let query = $state("");
  let paused = $state(false);
  let open = $state.raw<LogLine | null>(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(800);
  let scroller = $state<HTMLElement | null>(null);

  // New lines come in at the top, so the list stands still while it is paused,
  // scrolled down or being read.
  const still = $derived(paused || open !== null || scrollTop > ROW / 2);
  let held = $state.raw<LogLine[]>([]);
  $effect(() => {
    const now = logsStore.logs;
    if (!still || now.length === 0) held = now;
  });
  const lines = $derived(still ? held : logsStore.logs);
  const shown = $derived(shownLogs(lines, kind, query));
  const fresh = $derived.by(() => {
    if (!still) return 0;
    const last = held.at(-1)?.id ?? -1;
    return shownLogs(logsStore.logs.filter((line) => line.id > last), kind, query).length;
  });
  const range = $derived(
    rowWindow({ total: shown.length, rowHeight: ROW, scrollTop, viewportHeight, overscan: 8 }),
  );

  function toTop() {
    paused = false;
    open = null;
    scrollTop = 0;
    if (scroller) scroller.scrollTop = 0;
  }

  // Another list starts at its top.
  function restart() {
    open = null;
    scrollTop = 0;
    if (scroller) scroller.scrollTop = 0;
  }

  let copied = $state(false);
  async function copy(text: string, all = false) {
    try {
      await writeText(text);
      if (!all) return void appToast.success("Copied");
      copied = true;
      setTimeout(() => (copied = false), 1600);
    } catch (error) {
      appToast.error(error, { title: "Couldn't copy it" });
    }
  }

  function clear() {
    logsStore.clear();
    toTop();
  }

  const tone = (level: number) =>
    isError(level) ? "text-destructive" : isWarning(level) ? "text-warning" : "text-muted-foreground";
</script>

<HomeCard label="Logs" class="h-full min-h-0 overflow-hidden">
  <div class="flex shrink-0 flex-col gap-3.5 px-6 pt-5 pb-3" data-tauri-drag-region>
    <div class="flex items-center justify-between gap-4" data-tauri-drag-region>
      <h1 class="text-xl font-semibold tracking-tight">Logs</h1>
      <Tabs.Root
        value={kind}
        onValueChange={(value) => {
          kind = value as LogKind;
          restart();
        }}
      >
        <Tabs.List class="h-8.5!" aria-label="What to show">
          <Tabs.Trigger value="all" class="px-3 text-xs">Everything</Tabs.Trigger>
          <Tabs.Trigger value="warnings" class="px-3 text-xs">Warnings</Tabs.Trigger>
          <Tabs.Trigger value="errors" class="px-3 text-xs">Errors</Tabs.Trigger>
        </Tabs.List>
      </Tabs.Root>
    </div>
    <div class="flex items-center gap-2.5">
      <label
        class="bg-background border-border focus-within:border-ring flex h-9.5 min-w-0 flex-1 items-center gap-2.5 rounded-full border px-3.5"
      >
        <HugeiconsIcon icon={Search01Icon} class="text-muted-foreground size-4 shrink-0" />
        <input
          bind:value={query}
          oninput={restart}
          aria-label="Search logs"
          placeholder="Search logs"
          class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
        />
      </label>
      <Button
        variant={paused ? "default" : "secondary"}
        size="icon-lg"
        title={paused ? "Go on" : "Hold the list still"}
        aria-label={paused ? "Go on" : "Hold the list still"}
        aria-pressed={paused}
        onclick={() => (paused ? toTop() : (paused = true))}
      >
        {#if paused}<HugeiconsIcon icon={PlayIcon} />{:else}<HugeiconsIcon icon={PauseIcon} />{/if}
      </Button>
      <Button
        variant="secondary"
        size="lg"
        disabled={shown.length === 0}
        onclick={() => void copy(logsText(shown), true)}
      >
        {#if copied}<HugeiconsIcon icon={Tick02Icon} />{:else}<HugeiconsIcon icon={Copy01Icon} />{/if}
        {copied ? "Copied" : "Copy all"}
      </Button>
      <Button variant="secondary" size="lg" disabled={logsStore.logs.length === 0} onclick={clear}>
        <HugeiconsIcon icon={Delete02Icon} />
        Clear
      </Button>
    </div>
  </div>

  <div class="relative flex min-h-0 flex-1 flex-col">
    {#if shown.length === 0}
      {#if query.trim()}
        <Nothing
          icon={Search01Icon}
          title="Nothing matches “{query.trim()}”"
          text="Check the spelling, or clear the search."
          action="Clear search"
          onclick={() => (query = "")}
        />
      {:else if lines.length > 0}
        <Nothing
          icon={Tick02Icon}
          title={kind === "errors" ? "No errors" : "No warnings"}
          text="There are none in the latest logs."
        />
      {:else}
        <Nothing
          icon={File01Icon}
          title="No logs yet"
          text={profileStore.isRunning
            ? "What Zeytun does next appears here."
            : "Turn Zeytun on to see what it does."}
        />
      {/if}
    {:else}
      <div
        bind:this={scroller}
        bind:clientHeight={viewportHeight}
        onscroll={(event) => (scrollTop = event.currentTarget.scrollTop)}
        class="min-h-0 flex-1 thin-scroll ps-3 pe-1 pb-3"
      >
        <div role="list" aria-label="Logs">
          <div aria-hidden="true" style:height="{range.start * ROW}px"></div>
          {#each shown.slice(range.start, range.end) as line (line.id)}
            <div role="listitem" style:height="{ROW}px">
              <button
                type="button"
                aria-expanded={open?.id === line.id}
                onclick={() => (open = open?.id === line.id ? null : line)}
                class="focus-visible:ring-ring flex size-full items-center rounded-xl px-3 text-start text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-inset {isError(
                  line.level,
                )
                  ? 'bg-destructive-tint'
                  : open?.id === line.id
                    ? 'bg-muted'
                    : 'hover:bg-muted/50'}"
              >
                <span class="text-muted-foreground w-20.5 shrink-0 font-mono text-xs">{clockText(line.at)}</span>
                <span class="w-20.5 shrink-0 {tone(line.level)}">{levelText(line.level)}</span>
                <span class="min-w-0 flex-1 truncate font-mono text-xs">{line.message}</span>
              </button>
            </div>
          {/each}
          <div aria-hidden="true" style:height="{(shown.length - range.end) * ROW}px"></div>
        </div>
      </div>
    {/if}
    {#if fresh > 0}
      <Button size="sm" class="absolute top-2 left-1/2 -translate-x-1/2 text-xs shadow-lg" onclick={toTop}>
        <HugeiconsIcon icon={ArrowUp02Icon} />
        {fresh.toLocaleString("en-US")} new
      </Button>
    {/if}
  </div>

  {#if open}
    {@const line = open}
    <section aria-label="The whole line" class="border-border shrink-0 border-t px-6 py-4">
      <div class="mb-2 flex items-center gap-3 text-[13px]">
        <span class={tone(line.level)}>{levelText(line.level)}</span>
        <span class="text-muted-foreground flex-1 tabular-nums">{clockText(line.at)}</span>
        <Button variant="ghost" size="sm" class="text-xs" onclick={() => void copy(line.message)}>
          <HugeiconsIcon icon={Copy01Icon} />
          Copy
        </Button>
        <Button variant="ghost" size="icon-sm" class="-me-2" aria-label="Close" onclick={() => (open = null)}>
          <HugeiconsIcon icon={Cancel01Icon} />
        </Button>
      </div>
      <p class="max-h-28 thin-scroll font-mono text-xs leading-5 break-words whitespace-pre-wrap select-text">{line.message}</p>
    </section>
  {/if}
</HomeCard>
