<script lang="ts">
  import type { Snippet } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowLeft02Icon, Cancel01Icon } from "@hugeicons/core-free-icons";
  import { enter } from "$lib/actions/enter";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import { Button } from "$lib/components/ui/button";

  let {
    title,
    subtitle,
    icon,
    actions,
    footer,
    onback,
    onclose,
    children,
    swap,
  }: {
    title: string;
    subtitle?: string;
    icon?: Snippet;
    actions?: Snippet;
    footer?: Snippet;
    onback?: () => void;
    onclose?: () => void;
    children?: Snippet;
    /** What is shown, for panels that stay while it changes. */
    swap?: string;
  } = $props();
</script>

<HomeCard label={title} class="h-full min-h-0 overflow-hidden">
  <header use:enter={{ key: swap, y: 6 }} class="flex shrink-0 items-center gap-3 px-6 pt-6 pb-4">
    {#if onback}
      <Button variant="ghost" size="icon-sm" class="-ms-2" aria-label="Back" onclick={onback}>
        <HugeiconsIcon icon={ArrowLeft02Icon} />
      </Button>
    {/if}
    {@render icon?.()}
    <div class="min-w-0 flex-1">
      <h2 class="truncate text-xl leading-7 font-semibold tracking-tight" title={title}>{title}</h2>
      {#if subtitle}
        <p class="text-muted-foreground text-[13px]">{subtitle}</p>
      {/if}
    </div>
    {@render actions?.()}
    {#if onclose}
      <Button variant="ghost" size="icon-sm" class="-me-2" aria-label="Close" onclick={onclose}>
        <HugeiconsIcon icon={Cancel01Icon} />
      </Button>
    {/if}
  </header>
  <div use:enter={{ key: swap, y: 12, delay: 40 }} class="flex min-h-0 flex-1 flex-col gap-5 thin-scroll ps-6 pe-4 pb-6">
    {@render children?.()}
  </div>
  {#if footer}
    <footer class="flex shrink-0 flex-col gap-3 px-6 pt-3 pb-6">
      {@render footer()}
    </footer>
  {/if}
</HomeCard>
