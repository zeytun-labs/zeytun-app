<script lang="ts">
  // The "New connection" window. Rust owns the questions and shows the window
  // while there is something to say (src-tauri/src/connection_ask.rs); this
  // page only draws it, also after macOS reloaded a hidden page.
  import { onMount } from "svelte";
  import { fade, scale } from "svelte/transition";
  import { cubicIn, cubicOut } from "svelte/easing";
  import { prefersReducedMotion } from "svelte/motion";
  import { listen } from "@tauri-apps/api/event";
  import Card from "$lib/components/ask/card.svelte";
  import Done from "$lib/components/ask/done.svelte";
  import {
    CONNECTION_ASK_QUEUE_EVENT,
    connectionAskAnswer,
    connectionAskFit,
    connectionAskState,
    connectionAskUndo,
    type AskState,
  } from "$lib/core/api";
  import { logToFile } from "$lib/log";
  import { platform } from "$lib/platform";
  import { playSound } from "$lib/sounds";
  import { latencyStore } from "$lib/stores/latency.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";

  // Rust hides the window 200 ms after the last thing is gone.
  const LEAVE_MS = 150;

  let current = $state.raw<AskState>({ asks: [], answered: null });
  let height = $state(0);
  const asking = $derived(current.asks.length > 0);
  const ready = $derived(profileStore.profile !== null);

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void profileStore.load().catch((error) => console.error("connection-ask: no profile", error));
    void (async () => {
      const stop = await listen<AskState>(CONNECTION_ASK_QUEUE_EVENT, (event) => (current = event.payload));
      if (disposed) return stop();
      unlisten = stop;
      // Asked after subscribing, so no change can slip between the two.
      try {
        current = await connectionAskState();
      } catch (error) {
        console.error("connection-ask: failed to load the questions", error);
      }
      logToFile("info", `connection-ask: page ready, ${current.asks.length} waiting`);
    })();
    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  // The page lives on while hidden, so what it knows may be old by now.
  // `load` rather than `refresh`: only that notices the core is running.
  $effect(() => {
    if (!asking) return;
    void profileStore
      .load()
      .then(() => latencyStore.fetchLatenciesOnLoad())
      .catch((error) => console.error("connection-ask: refresh failed", error));
    const timer = setTimeout(() => playSound("ask"), 120);
    return () => clearTimeout(timer);
  });

  /** Only the padding: nothing is drawn yet, or all of it just left. */
  const EMPTY = 40;
  $effect(() => {
    if (height > EMPTY) void connectionAskFit(Math.ceil(height)).catch(() => {});
  });

  const ms = (value: number) => (prefersReducedMotion.current ? 0 : value);
</script>

<!-- As tall as its content; the window follows. The padding is for shadows. -->
<div class="h-screen w-screen overflow-hidden font-sans antialiased select-none">
  <div
    bind:offsetHeight={height}
    class="flex gap-3 p-5 {platform === 'windows' ? 'flex-col-reverse' : 'flex-col'}"
  >
    {#if asking && ready}
      <!-- Never from opacity 0: if painting starts late it is still readable. -->
      <div
        in:scale={{ duration: ms(220), start: 0.96, opacity: 1, easing: cubicOut }}
        out:scale={{ duration: ms(LEAVE_MS), start: 0.96, opacity: 0, easing: cubicIn }}
      >
        <Card asks={current.asks} onanswer={connectionAskAnswer} />
      </div>
    {/if}
    {#if current.answered}
      <div in:fade={{ duration: ms(150) }} out:fade={{ duration: ms(LEAVE_MS) }}>
        <Done answered={current.answered} onundo={connectionAskUndo} />
      </div>
    {/if}
  </div>
</div>
