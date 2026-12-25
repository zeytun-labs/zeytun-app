<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon } from "@hugeicons/core-free-icons";
  import Dot from "./dot.svelte";
  import { placeName } from "./places";

  let { to, orphaned = false }: { to: string; orphaned?: boolean } = $props();
</script>

{#if orphaned}
  <span class="text-warning flex" title="The server this rule used was deleted">
    <HugeiconsIcon icon={Alert02Icon} class="size-4" />
    <span class="sr-only">The server this rule used was deleted</span>
  </span>
{/if}
<Dot {to} />
<span class="truncate">{placeName(to)}</span>
