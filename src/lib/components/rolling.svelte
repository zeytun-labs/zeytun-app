<script lang="ts">
  import { onMount } from "svelte";

  // A number whose digits roll to their new value. Needs `tabular-nums`.
  let {
    value,
    fromZero = false,
    class: className = "",
  }: {
    value: string | number;
    /** Rolls up when it appears, not only when it changes. */
    fromZero?: boolean;
    class?: string;
  } = $props();

  // svelte-ignore state_referenced_locally
  let waiting = $state(fromZero);
  onMount(() => {
    const frame = requestAnimationFrame(() => (waiting = false));
    return () => cancelAnimationFrame(frame);
  });

  const text = $derived(String(value));
  // Keyed by the place of a digit, so 9.8 to 10.2 rolls ones into ones.
  const parts = $derived.by(() => {
    const dot = text.search(/[^\d,]/);
    const ones = dot < 0 ? text.length : dot;
    return [...text].map((char, i) => ({ char, key: `${/\d/.test(char) ? "d" : char}${i - ones}` }));
  });
</script>

<span class="whitespace-pre {className}">
  <span class="sr-only">{text}</span><span aria-hidden="true"
    >{#each parts as { char, key } (key)}{#if key[0] === "d"}<span class="digit"
          ><span class="invisible">{char}</span><span class="strip" style:transform="translateY(-{waiting ? 0 : Number(char) * 10}%)"
            >{#each { length: 10 }, n}<span class="block">{n}</span>{/each}</span
          ></span
        >{:else}{char}{/if}{/each}</span
  >
</span>

<style>
  .digit {
    position: relative;
    display: inline-block;
    /* Not overflow: hidden, which would move the baseline. */
    clip-path: inset(0);
  }
  .strip {
    position: absolute;
    inset-inline: 0;
    top: 0;
    transition: transform 450ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  @media (prefers-reduced-motion: reduce) {
    .strip {
      transition: none;
    }
  }
</style>
