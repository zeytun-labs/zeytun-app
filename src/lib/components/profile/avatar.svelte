<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { getProfileIcon } from "$lib/core/profile-icons";

  let { name, icon }: { name: string; icon?: string | null } = $props();
  const picture = $derived(getProfileIcon(icon));
</script>

{#key icon}
  {#if picture}
    <HugeiconsIcon icon={picture} class="size-4" />
  {:else}
    <span class="text-xs font-semibold" aria-hidden="true">{(name.trim()[0] ?? "?").toUpperCase()}</span>
  {/if}
{/key}
