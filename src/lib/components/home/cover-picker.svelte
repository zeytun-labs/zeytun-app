<script lang="ts">
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { tick } from "svelte";
  import { cubicOut } from "svelte/easing";
  import { prefersReducedMotion } from "svelte/motion";
  import { slide } from "svelte/transition";
  import Mark from "$lib/components/servers/mark.svelte";
  import { SLIDE_MS, slidingChoices } from "$lib/actions/sliding-highlight";
  import { enter } from "$lib/actions/enter";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    BrowserIcon,
    LaptopIcon,
    Plug01Icon,
    SquareLock02Icon,
  } from "@hugeicons/core-free-icons";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { cn } from "$lib/utils";
  import { platform } from "$lib/platform";
  import { appToast } from "$lib/toast";
  import { coverHint, type CoverMode } from "$lib/power";
  import { powerStore } from "$lib/stores/power.svelte";
  import { isValidListenPort } from "$lib/components/settings/validation";

  const options: { mode: CoverMode; title: string; icon: typeof BrowserIcon }[] =
    [
      { mode: "system-proxy", title: "System Proxy", icon: BrowserIcon },
      { mode: "tun", title: "TUN", icon: LaptopIcon },
      { mode: "proxy-only", title: "Proxy only", icon: Plug01Icon },
    ];

  const selected = $derived(
    options.find((option) => option.mode === powerStore.mode) ?? options[0],
  );
  const locked = $derived(powerStore.phase !== "off");

  const grow = () => ({ duration: prefersReducedMotion.current ? 0 : SLIDE_MS, easing: cubicOut });

  // The locked picker is much shorter. Without this the power button above
  // would jump to its new place.
  let box: HTMLElement;
  $effect.pre(() => {
    void locked;
    const before = box?.offsetHeight;
    if (!before || prefersReducedMotion.current) return;
    void tick().then(() => {
      const after = box.offsetHeight;
      if (after === before) return;
      box.animate(
        [
          { height: `${before}px`, overflow: "clip" },
          { height: `${after}px`, overflow: "clip" },
        ],
        { duration: 320, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
      );
    });
  });

  let copied = $state(false);
  let portDraft = $state("");
  let portInvalid = $state(false);
  $effect(() => {
    portDraft = String(powerStore.port);
    portInvalid = false;
  });

  function unavailable(mode: CoverMode) {
    return mode === "system-proxy" && platform === "linux";
  }

  async function pick(mode: CoverMode) {
    if (mode === powerStore.mode) return;
    try {
      await powerStore.setMode(mode);
    } catch (error) {
      appToast.error(error, { title: "Couldn't change which apps to cover" });
    }
  }

  function onArrow(event: KeyboardEvent) {
    const step =
      event.key === "ArrowDown" || event.key === "ArrowRight"
        ? 1
        : event.key === "ArrowUp" || event.key === "ArrowLeft"
          ? -1
          : 0;
    if (!step) return;
    event.preventDefault();
    const usable = options.filter((option) => !unavailable(option.mode));
    const at = usable.findIndex((option) => option.mode === powerStore.mode);
    const next = usable[(at + step + usable.length) % usable.length];
    const group = event.currentTarget as HTMLElement;
    group.querySelector<HTMLElement>(`[data-mode="${next.mode}"]`)?.focus();
    void pick(next.mode);
  }

  async function savePort() {
    if (portDraft === String(powerStore.port)) return;
    if (!/^\d+$/.test(portDraft) || !isValidListenPort(portDraft)) {
      portInvalid = true;
      return;
    }
    try {
      await powerStore.setPort(Number(portDraft));
    } catch (error) {
      appToast.error(error, { title: "Couldn't change the port" });
    }
  }

  async function copyAddress() {
    try {
      await writeText(powerStore.address);
      copied = true;
      setTimeout(() => (copied = false), 1600);
    } catch (error) {
      appToast.error(error, { title: "Couldn't copy the address" });
    }
  }
</script>

{#snippet copyButton()}
  <button
    type="button"
    onclick={copyAddress}
    class="focus-visible:ring-ring hover:bg-foreground/5 flex h-7 shrink-0 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium outline-none focus-visible:ring-2"
  >
    <CopyMark {copied} />
  </button>
{/snippet}

<div bind:this={box} class="flex w-full shrink-0 flex-col gap-3">
  <h2 id="cover-title" class="sr-only">Which apps to cover</h2>

  {#if locked}
    <div class="bg-primary-tint rounded-[20px] p-3.5" use:enter>
      <div class="flex items-center gap-3">
        <HugeiconsIcon icon={selected.icon} class="size-5 shrink-0" />
        <div class="min-w-0 flex-1">
          <div class="text-sm font-medium">{selected.title}</div>
          <div class="text-muted-foreground text-xs">
            {coverHint(selected.mode, platform).split(". ")[0]}
          </div>
        </div>
        <HugeiconsIcon icon={SquareLock02Icon} class="size-4.5 shrink-0" />
      </div>
      {#if selected.mode === "proxy-only"}
        <div
          class="bg-background mt-3 flex h-9 items-center justify-between rounded-xl ps-3 pe-1"
        >
          <span class="font-mono text-xs select-text">{powerStore.address}</span>
          {@render copyButton()}
        </div>
      {/if}
    </div>
    <p class="text-muted-foreground text-xs">
      {powerStore.phase === "starting"
        ? "Click the button again to stop"
        : "Turn Zeytun off to change this"}
    </p>
  {:else}
    <div
      use:slidingChoices
      use:enter
      role="radiogroup"
      tabindex="-1"
      aria-labelledby="cover-title"
      class="bg-background flex flex-col rounded-[20px] p-1"
      onkeydown={onArrow}
    >
      {#each options as option (option.mode)}
        {@const checked = option.mode === powerStore.mode}
        {@const off = unavailable(option.mode)}
        <div class="rounded-2xl" data-item={off ? undefined : ""} data-active={checked || undefined}>
          <button
            type="button"
            role="radio"
            data-mode={option.mode}
            aria-checked={checked}
            tabindex={checked ? 0 : -1}
            disabled={off || powerStore.savingMode}
            onclick={() => pick(option.mode)}
            class={cn(
              "focus-visible:ring-ring flex w-full items-center gap-3 rounded-2xl px-3.5 py-2.5 text-start outline-none focus-visible:ring-2",
              off && "text-muted-foreground",
            )}
          >
            <HugeiconsIcon icon={option.icon} class="size-5 shrink-0" />
            <span class="min-w-0 flex-1">
              <span class="block text-sm font-medium">{option.title}</span>
              <span class="text-muted-foreground block text-xs">
                {coverHint(option.mode, platform)}
              </span>
            </span>
            {#if !off}<Mark on={checked} />{/if}
          </button>
          {#if checked && option.mode === "proxy-only"}
            <div class="px-3.5 pb-3.5" transition:slide={grow()}>
              <div
                class={cn(
                  "bg-background flex h-9 items-center rounded-xl border ps-3 pe-1",
                  portInvalid ? "border-destructive" : "border-transparent",
                )}
              >
                <span class="text-muted-foreground font-mono text-xs"
                  >127.0.0.1:</span
                >
                <input
                  aria-label="Port"
                  aria-invalid={portInvalid || undefined}
                  inputmode="numeric"
                  maxlength="5"
                  bind:value={portDraft}
                  oninput={() => (portInvalid = false)}
                  onblur={savePort}
                  onkeydown={(event) => {
                    event.stopPropagation();
                    if (event.key === "Enter") event.currentTarget.blur();
                  }}
                  class="w-full min-w-0 bg-transparent font-mono text-xs outline-none"
                />
                {@render copyButton()}
              </div>
              {#if portInvalid}
                <p class="text-destructive pt-1.5 text-xs" transition:slide={grow()}>
                  Enter a port between 1 and 65535
                </p>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>
