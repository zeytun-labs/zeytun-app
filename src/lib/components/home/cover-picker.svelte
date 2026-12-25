<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    BrowserIcon,
    Copy01Icon,
    LaptopIcon,
    Plug01Icon,
    SquareLock02Icon,
    Tick02Icon,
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
    {#if copied}
      <HugeiconsIcon icon={Tick02Icon} class="size-4" />
    {:else}
      <HugeiconsIcon icon={Copy01Icon} class="size-4" />
    {/if}
    {copied ? "Copied" : "Copy"}
  </button>
{/snippet}

<div class="flex w-full flex-col gap-3">
  <h2 id="cover-title" class="text-sm font-medium">Which apps to cover</h2>

  {#if locked}
    <div class="bg-primary-tint rounded-[20px] p-3.5">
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
      role="radiogroup"
      tabindex="-1"
      aria-labelledby="cover-title"
      class="bg-background flex flex-col rounded-[20px] p-1"
      onkeydown={onArrow}
    >
      {#each options as option (option.mode)}
        {@const checked = option.mode === powerStore.mode}
        {@const off = unavailable(option.mode)}
        <div class={cn("rounded-2xl", checked && "bg-primary-tint")}>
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
              !checked && !off && "hover:bg-foreground/5",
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
            {#if checked}
              <span
                class="bg-primary text-primary-foreground flex size-4.5 shrink-0 items-center justify-center rounded-full"
              >
                <HugeiconsIcon icon={Tick02Icon} strokeWidth={2.5} class="size-3" />
              </span>
            {:else if !off}
              <span
                class="border-chart-3 size-4.5 shrink-0 rounded-full border-[1.5px]"
              ></span>
            {/if}
          </button>
          {#if checked && option.mode === "proxy-only"}
            <div class="px-3.5 pb-3.5">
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
                <p class="text-destructive mt-1.5 text-xs">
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
