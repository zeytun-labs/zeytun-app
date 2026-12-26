<script lang="ts">
  // The "New connection" window. Rust owns the questions and shows the window
  // while there is something to say (src-tauri/src/connection_ask.rs); this
  // page only draws it, also after macOS reloaded a hidden page.
  import { onMount } from "svelte";
  import { flip } from "svelte/animate";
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
    type AskAnswer,
    type AskState,
  } from "$lib/core/api";
  import { logToFile } from "$lib/log";
  import { platform } from "$lib/platform";
  import { playSound } from "$lib/sounds";
  import { latencyStore } from "$lib/stores/latency.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";

  // Rust hides the window 300 ms after the last thing is gone.
  const LEAVE_MS = 220;
  const COME_MS = 380;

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

  const ms = (value: number) => (prefersReducedMotion.current ? 0 : value);

  /** Only the padding: nothing is drawn yet, or all of it just left. */
  const EMPTY = 40;
  let fitted = 0;
  $effect(() => {
    const wanted = Math.ceil(height);
    if (wanted <= EMPTY) return;
    const fit = () => {
      fitted = wanted;
      void connectionAskFit(wanted).catch(() => {});
    };
    // Room for something bigger is needed at once. A smaller window waits
    // until what is leaving has left, or it would be cut off.
    if (wanted >= fitted) return fit();
    const timer = setTimeout(fit, ms(LEAVE_MS) + 60);
    return () => clearTimeout(timer);
  });

  // Keyed, so a part that leaves gives up its place at once and the other
  // moves over instead of jumping there when it is gone.
  const parts = $derived([
    ...(asking && ready ? (["card"] as const) : []),
    ...(current.answered ? (["done"] as const) : []),
  ]);

  /** From where the window sits on the screen: top on macOS, bottom on Windows. */
  const edge = platform === "windows" ? 1 : -1;

  function come(node: Element, { part }: { part: "card" | "done" }) {
    return {
      duration: ms(COME_MS),
      easing: cubicOut,
      // Never from opacity 0: if painting starts late it is still readable.
      css: (t: number, u: number) =>
        `transform: translateY(${u * edge * (part === "card" ? 18 : 10)}px) scale(${1 - u * 0.05}); opacity: ${0.35 + 0.65 * t}`,
    };
  }

  function leave(node: Element) {
    // Svelte may already hold it in its old place with a transform.
    const { transform } = getComputedStyle(node);
    const held = transform === "none" ? "" : transform;
    return {
      duration: ms(LEAVE_MS),
      easing: cubicIn,
      css: (t: number, u: number) =>
        `transform: ${held} translateY(${u * edge * 14}px) scale(${1 - u * 0.06}); opacity: ${t}`,
    };
  }

  async function answer(given: AskAnswer) {
    await connectionAskAnswer(given);
    playSound(given.to === "block" ? "switch-off" : "switch-on");
  }
</script>

<!-- As tall as its content; the window follows. The padding is for shadows. -->
<div class="h-screen w-screen overflow-hidden font-sans antialiased select-none">
  <div
    bind:offsetHeight={height}
    class="relative flex gap-3 p-5 {platform === 'windows' ? 'flex-col-reverse' : 'flex-col'}"
  >
    {#each parts as part (part)}
      <div
        animate:flip={{ duration: ms(300), easing: cubicOut }}
        in:come={{ part }}
        out:leave
        class={part === "card" ? "z-1" : ""}
      >
        {#if part === "card"}
          <Card asks={current.asks} onanswer={answer} />
        {:else if current.answered}
          <Done answered={current.answered} onundo={connectionAskUndo} />
        {/if}
      </div>
    {/each}
  </div>
</div>
