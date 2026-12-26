<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion";
  import { slide } from "svelte/transition";
  import ConnectCard from "$lib/components/home/connect-card.svelte";
  import ServerCard from "$lib/components/home/server-card.svelte";
  import FirstServers from "$lib/components/home/first-servers.svelte";
  import SpeedCard from "$lib/components/home/speed-card.svelte";
  import UsageCard from "$lib/components/home/usage-card.svelte";
  import { powerStore } from "$lib/stores/power.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";

  const live = $derived(
    powerStore.phase === "on" || powerStore.phase === "starting",
  );
</script>

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <!-- 420px at the default window; gives way first on narrow windows. -->
  <div class="w-105 min-w-80 shrink-[99]">
    <ConnectCard />
  </div>
  <div class="flex min-w-120 flex-1 flex-col gap-3">
    {#if profileStore.hasNoServers && powerStore.phase === "off"}
      <FirstServers />
    {:else}
      <ServerCard />
      {#if live}
        <div class="shrink-0" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 320 }}><SpeedCard /></div>
      {/if}
      <UsageCard />
    {/if}
  </div>
</div>
