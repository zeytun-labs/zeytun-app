<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Tick02Icon } from "@hugeicons/core-free-icons";

  let { on }: { on: boolean } = $props();
</script>

<span
  aria-hidden="true"
  class="flex size-4.5 shrink-0 items-center justify-center rounded-full border-[1.5px] transition-colors duration-200 {on
    ? 'bg-primary text-primary-foreground border-primary'
    : 'border-chart-3'}"
>
  <HugeiconsIcon
    icon={Tick02Icon}
    strokeWidth={2.5}
    class="size-3 transition-[scale,opacity] duration-200 ease-out motion-reduce:transition-none {on
      ? ''
      : 'scale-50 opacity-0'}"
  />
</span>
