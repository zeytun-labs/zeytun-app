<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import type { GlobeIcon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";

  let {
    icon,
    title,
    text,
    action,
    onclick,
  }: {
    icon: typeof GlobeIcon;
    title: string;
    text?: string;
    action?: string;
    onclick?: () => void;
  } = $props();
</script>

<div class="flex flex-1 flex-col items-center justify-center gap-4 px-8 py-12 text-center">
  <span class="bg-muted flex size-14 items-center justify-center rounded-2xl">
    <HugeiconsIcon {icon} class="text-muted-foreground size-6.5" />
  </span>
  <div class="max-w-72">
    <h2 class="text-[15px] font-medium break-words">{title}</h2>
    {#if text}<p class="text-muted-foreground mt-1.5 text-[13px] leading-5">{text}</p>{/if}
  </div>
  {#if action}<Button variant="secondary" size="lg" {onclick}>{action}</Button>{/if}
</div>
