<script lang="ts">
  import type { Snippet } from "svelte";
  import { cn } from "$lib/utils";

  let {
    label,
    class: className,
    children,
  }: { label: string; class?: string; children: Snippet } = $props();
</script>

<section
  aria-label={label}
  class={cn(
    "bg-card border-border flex min-w-0 flex-col rounded-[28px] border",
    className,
  )}
>
  {@render children()}
</section>
