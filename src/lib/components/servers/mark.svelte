<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Tick02Icon } from "@hugeicons/core-free-icons";

  let { on }: { on: boolean } = $props();
</script>

<span
  aria-hidden="true"
  class="flex size-4.5 shrink-0 items-center justify-center rounded-full {on
    ? 'bg-primary text-primary-foreground'
    : 'border-chart-3 border-[1.5px]'}"
>
  {#if on}<HugeiconsIcon icon={Tick02Icon} strokeWidth={2.5} class="size-3" />{/if}
</span>
