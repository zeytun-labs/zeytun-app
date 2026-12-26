<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Copy01Icon, Tick02Icon } from "@hugeicons/core-free-icons";

  /**
   * Icon + label for a copy button. When `copied` turns on, the copy icon
   * gives way to a tick that pops in and the label rolls up to "Copied". That
   * is the whole confirmation: no toast.
   *
   * Both labels share one grid cell, so the button keeps the width of the
   * longer one and never jumps when the text changes.
   */
  let {
    copied,
    label = "Copy",
    done = "Copied",
    iconClass = "size-4",
    iconOnly = false,
  }: {
    copied: boolean;
    label?: string;
    done?: string;
    iconClass?: string;
    iconOnly?: boolean;
  } = $props();
</script>

<span class="copy-icons" data-copied={copied || undefined} aria-hidden="true">
  <HugeiconsIcon icon={Copy01Icon} class="copy-idle {iconClass}" />
  <HugeiconsIcon icon={Tick02Icon} class="copy-done {iconClass}" />
</span>
{#if iconOnly}
  <span class="sr-only" aria-live="polite">{copied ? done : label}</span>
{:else}
  <span class="copy-labels" data-copied={copied || undefined} aria-live="polite">
    <span class="copy-idle" aria-hidden={copied}>{label}</span>
    <span class="copy-done" aria-hidden={!copied}>{done}</span>
  </span>
{/if}

<style>
  .copy-icons,
  .copy-labels {
    display: inline-grid;
    flex-shrink: 0;
  }
  .copy-icons > :global(*),
  .copy-labels > * {
    grid-area: 1 / 1;
    transition:
      transform 320ms cubic-bezier(0.22, 1, 0.36, 1),
      opacity 200ms ease;
  }
  .copy-labels {
    overflow: hidden;
    text-align: start;
  }

  /* Idle: copy icon and label in place, tick and "Copied" waiting. */
  .copy-icons > :global(.copy-done) {
    opacity: 0;
    transform: scale(0.4) rotate(-30deg);
  }
  .copy-labels > .copy-done {
    opacity: 0;
    transform: translateY(70%);
  }

  /* Copied: the copy mark leaves, the tick pops in with a little overshoot. */
  .copy-icons[data-copied] > :global(.copy-idle) {
    opacity: 0;
    transform: scale(0.4);
  }
  .copy-icons[data-copied] > :global(.copy-done) {
    opacity: 1;
    transform: none;
    transition:
      transform 420ms cubic-bezier(0.34, 1.56, 0.64, 1),
      opacity 160ms ease;
  }
  .copy-labels[data-copied] > .copy-idle {
    opacity: 0;
    transform: translateY(-70%);
  }
  .copy-labels[data-copied] > .copy-done {
    opacity: 1;
    transform: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .copy-icons > :global(*),
    .copy-labels > * {
      transition: opacity 120ms ease;
      transform: none !important;
    }
  }
</style>
