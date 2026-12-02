<script lang="ts">
  import { onMount } from "svelte";
  import { scale } from "svelte/transition";
  import { cubicIn, cubicOut } from "svelte/easing";
  import { listen } from "@tauri-apps/api/event";
  import {
    CONNECTION_ASK_QUEUE_EVENT,
    connectionAskQueue,
    coreDecideConnectionAsk,
    type PendingAsk,
  } from "$lib/core/api";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { errorMessage } from "$lib/errors";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { Label } from "$lib/components/ui/label/index.js";
  import * as Select from "$lib/components/ui/select/index.js";
  import ProcessIcon from "../../routes/process/components/process-icon.svelte";
  import { ShineBorder } from "./magic/shine-border";
  import { logToFile } from "$lib/log";

  // Rust hides the window 200 ms after the queue empties; the leave
  // transition must finish before that.
  const HIDE_MS = 180;

  // The queue and the window's visibility are owned by Rust
  // (src-tauri/src/connection_ask.rs). This page only renders them: it pulls
  // the queue on every mount — including a reload after macOS killed the
  // WebView process — and replaces it on every change Rust publishes.
  let queue = $state.raw<PendingAsk[]>([]);
  let current = $derived(queue[0] ?? null);
  let outbound = $state("direct");
  let remember = $state(true);
  let busy = $state(false);

  function resetDraft() {
    remember =
      profileStore.profile?.local_proxy?.connection_ask?.remember_default ??
      true;
    outbound = "direct";
  }

  // A new request on top gets a fresh draft (outbound + remember).
  let draftFor: string | null = null;
  $effect(() => {
    const id = current?.id ?? null;
    if (id && id !== draftFor) resetDraft();
    draftFor = id;
  });

  const options = $derived.by(() => {
    const builtin = [{ tag: "direct", name: "Direct" }];
    const policies =
      profileStore.profile?.policies.map((p) => ({
        tag: p.tag,
        name: p.name || p.tag,
      })) ?? [];
    const proxies =
      profileStore.profile?.proxies
        .filter((p) => p.enabled)
        .map((p) => ({ tag: p.tag, name: p.title || p.tag })) ?? [];
    // Root policy leaks as "ROOT_POLICY" or "root-policy" — drop case-insensitively.
    return [...builtin, ...policies, ...proxies].filter(
      (o) => o.tag.toLowerCase().replaceAll("-", "_") !== "root_policy",
    );
  });

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void (async () => {
      const stop = await listen<PendingAsk[]>(CONNECTION_ASK_QUEUE_EVENT, (ev) => {
        queue = ev.payload;
      });
      if (disposed) return stop();
      unlisten = stop;
      // Pull after subscribing so no change can slip between the two.
      try {
        queue = await connectionAskQueue();
      } catch (err) {
        console.error("connection-ask: failed to load the queue", err);
      }
      logToFile("info", `connection-ask: page ready, ${queue.length} pending`);
    })();
    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  async function decide(reject: boolean, useFinal = false) {
    if (!current || busy) return;
    const ask = current;
    busy = true;
    try {
      const out = reject ? "block" : useFinal ? "" : outbound;
      // Rust removes the ask from the queue (and hides the window when it
      // was the last one) once the core has applied the decision.
      await coreDecideConnectionAsk({
        id: ask.id,
        outbound: out === "block" ? "" : out,
        reject: reject || out === "block",
        remember: remember && !useFinal,
        process_path: ask.process_path,
        process_bundle: ask.process_bundle ?? undefined,
        dest_host: ask.dest_host,
        group_by: ask.group_by,
      });
    } catch (e) {
      console.error("connection-ask decide failed", errorMessage(e), e);
    } finally {
      busy = false;
    }
  }
</script>

{#if current}
  <div class="relative m-4 w-full h-full flex justify-center items-center">
    <!-- ambient glow behind the card (lime + orange, breathing).
         Absolute layer overhanging the card so NO layer edge falls inside the
         window (WKWebView-safe: no mask, no fixed). Pixel gradients fade out
         completely before every window edge -> no clip line possible. -->
    <!-- No enter/leave transition on the glow: it must never be on screen
         in a state the card isn't. -->
    <div
      aria-hidden="true"
      class="pointer-events-none absolute left-0 right-0 top-0 bottom-0"
    >
      <div class="glow-blob glow-lime motion-safe:animate-glow-lime"></div>
      <div class="glow-blob glow-orange motion-safe:animate-glow-orange"></div>
    </div>

    <!-- Enter: scale only, never from opacity 0. If WebKit starts painting
         late and the animation stalls, the card is still fully visible. -->
    <div
      class="min-w-md bg-popover bg-no-repeat bg-size-[100%_150px] ring-foreground/5 dark:ring-foreground/10 grid rounded-4xl text-sm shadow-xl ring-1 outline-none bg-linear-to-r from-yellow-400 to-lime-500 to-40% relative overflow-hidden"
      data-tauri-drag-region
      in:scale={{ duration: 220, start: 0.94, opacity: 1, easing: cubicOut }}
      out:scale={{
        duration: HIDE_MS,
        start: 0.92,
        opacity: 0,
        easing: cubicIn,
      }}
    >
      <ShineBorder shineColor={["#A6FE8F", "#FFBE7B"]} />

      <div class="text-center py-1.5 text-popover font-bold">
        NEW CONNECTION
      </div>
      <div
        class="grid gap-6 bg-popover text-popover-foreground p-6 rounded-[24px]"
      >
        <div class="flex items-center gap-3">
          <ProcessIcon
            name={current.process_name}
            path={current.process_path}
            class="size-10 shrink-0 rounded-lg"
          />
          <div class="flex min-w-0 flex-col">
            <h2
              class="text-base font-semibold truncate"
              title={current.process_path}
            >
              {current.process_name}
            </h2>
            <p class="text-muted-foreground text-sm">
              pick outbound or wait for FINAL timeout.
            </p>
          </div>
        </div>

        <div class="space-y-3 text-sm">
          <div class="flex gap-2">
            <span class="text-muted-foreground">Destination</span>
            <span class="truncate"
              >{current.dest_host}{current.dest_port
                ? `:${current.dest_port}`
                : ""}</span
            >
          </div>

          <div class="space-y-2">
            <Label>Action</Label>
            <Select.Root
              type="single"
              value={outbound}
              onValueChange={(v) => {
                if (v) outbound = v;
              }}
            >
              <Select.Trigger class="w-full">
                {options.find((o) => o.tag === outbound)?.name || outbound}
              </Select.Trigger>
              <Select.Content>
                <Select.Group>
                  {#each options as opt (opt.tag)}
                    <Select.Item value={opt.tag} label={opt.name}
                      >{opt.name}</Select.Item
                    >
                  {/each}
                </Select.Group>
              </Select.Content>
            </Select.Root>
          </div>

          <div class="flex items-center gap-2 pt-2">
            <Switch id="ask-remember" bind:checked={remember} />
            <Label for="ask-remember" class="font-normal"
              >Remember (add process rule)</Label
            >
          </div>
        </div>

        <div class="flex gap-2 flex-row justify-end">
          <Button variant="outline" disabled={busy} onclick={() => decide(true)}
            >Block</Button
          >
          <Button
            variant="secondary"
            disabled={busy}
            onclick={() => decide(false, true)}>Use FINAL</Button
          >
          <Button class="flex-1" disabled={busy} onclick={() => decide(false)}
            >Allow</Button
          >
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .glow-blob {
    position: absolute;
    inset: 0;
    will-change: transform, opacity;
  }

  /* Two breathing blooms around the card (lime top-left, orange bottom-right).
     Window is 680x650 so the 300px blob fade circles stay fully inside the
     window at the animation extremes. transform-origin pins breathing to the
     gradient center. */
  .glow-lime {
    background: radial-gradient(
      40% 40% at 33% 36%,
      rgba(132, 204, 22, 0.6),
      transparent 75%
    );
    transform-origin: 38% 40%;
  }

  .glow-orange {
    background: radial-gradient(
      40% 40% at 67% 64%,
      rgba(245, 158, 11, 0.6),
      transparent 75%
    );
    transform-origin: 60% 58%;
  }
</style>
