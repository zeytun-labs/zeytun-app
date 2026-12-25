<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    hint,
    problem,
    label = false,
    children,
  }: {
    title: string;
    hint?: string;
    /** Shown in place of the hint. */
    problem?: string | null;
    /** The whole row belongs to the switch in it. */
    label?: boolean;
    children: Snippet;
  } = $props();
</script>

<svelte:element this={label ? "label" : "div"} class="flex min-h-9.5 items-center gap-6">
  <span class="min-w-0 flex-1">
    <span class="block text-[13px] leading-5 font-medium">{title}</span>
    {#if problem}
      <span class="text-destructive block text-xs" role="alert">{problem}</span>
    {:else if hint}
      <span class="text-muted-foreground block text-xs">{hint}</span>
    {/if}
  </span>
  {@render children()}
</svelte:element>
