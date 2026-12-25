<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon, GlobeIcon, CancelCircleIcon } from "@hugeicons/core-free-icons";

  let { action, failed, large = false }: { action: string; failed: boolean; large?: boolean } =
    $props();
</script>

<span
  aria-hidden="true"
  class="flex shrink-0 items-center justify-center {large ? 'size-10 rounded-xl' : 'size-9 rounded-xl'} {failed
    ? 'bg-destructive-tint text-destructive'
    : 'bg-muted text-muted-foreground'}"
>
  <HugeiconsIcon
    icon={failed ? Alert02Icon : action === "block" ? CancelCircleIcon : GlobeIcon}
    class={large ? "size-5.5" : "size-4.5"}
  />
</span>
