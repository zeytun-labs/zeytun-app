<script lang="ts">
  import { cn } from "$lib/utils";
  import { powerStore } from "$lib/stores/power.svelte";

  /** Smaller, to leave room for a problem box. */
  let { compact = false, disabled = false }: { compact?: boolean; disabled?: boolean } = $props();

  const phase = $derived(powerStore.phase);
  const busy = $derived(phase === "starting" || phase === "stopping");
</script>

<div
  class={cn(
    "relative flex shrink-0 items-center justify-center transition-[width,height] duration-300 motion-reduce:transition-none",
    compact ? "size-36" : "size-52 [@media(max-height:740px)]:size-44",
  )}
>
  <span
    aria-hidden="true"
    class={cn(
      "absolute inset-0 rounded-full border transition-colors duration-500",
      phase === "off" ? "border-border" : "bg-primary-tint border-transparent",
    )}
  ></span>

  {#if busy}
    <svg
      aria-hidden="true"
      viewBox="0 0 208 208"
      class="text-primary absolute inset-0 size-full motion-safe:animate-spin [animation-duration:1.4s]"
    >
      <circle
        cx="104"
        cy="104"
        r="102"
        fill="none"
        stroke="currentColor"
        stroke-width="4"
        stroke-linecap="round"
        stroke-dasharray="180 641"
      />
    </svg>
  {/if}

  <button
    type="button"
    aria-pressed={powerStore.isOn}
    aria-label={phase === "off"
      ? "Turn Zeytun on"
      : phase === "starting"
        ? "Stop turning on"
        : "Turn Zeytun off"}
    disabled={disabled || phase === "stopping" || powerStore.savingMode}
    onclick={() => void powerStore.toggle()}
    class={cn(
      "focus-visible:ring-ring relative flex size-[77%] items-center justify-center rounded-full border outline-none focus-visible:ring-4",
      "transition-[background-color,color,transform] duration-300 active:scale-[0.97] motion-reduce:transition-none",
      phase === "off" && "bg-muted border-border",
      phase === "off" && (disabled ? "text-muted-foreground" : "text-foreground hover:bg-chart-5"),
      phase === "on" &&
        "bg-primary text-primary-foreground border-transparent hover:brightness-105",
      busy && "bg-primary/50 text-primary-foreground border-transparent",
    )}
  >
    <svg aria-hidden="true" viewBox="0 0 48 48" class="size-1/3" fill="none">
      <path
        d="M24 3.5v18M15.8 8.4a18.5 18.5 0 1 0 16.4 0"
        stroke="currentColor"
        stroke-width="3.2"
        stroke-linecap="round"
      />
    </svg>
  </button>
</div>
