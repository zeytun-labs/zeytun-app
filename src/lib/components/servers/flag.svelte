<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { InternetIcon } from "@hugeicons/core-free-icons";

  let { flag, large = false }: { flag: string | null; large?: boolean } = $props();
</script>

<span
  aria-hidden="true"
  class="flex shrink-0 items-center justify-center leading-none {large ? 'w-9 text-[30px]' : 'w-6 text-xl'}"
>
  {#if flag}
    {flag}
  {:else}
    <HugeiconsIcon icon={InternetIcon} class="text-muted-foreground {large ? 'size-7' : 'size-4.5'}" />
  {/if}
</span>
