<script lang="ts">
  import { enter } from "$lib/actions/enter";
  import { slidingHighlight } from "$lib/actions/sliding-highlight";
  import { page } from "$app/state";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import RestartBar from "$lib/components/restart-bar.svelte";
  import About from "$lib/components/settings/about.svelte";
  import General from "$lib/components/settings/general.svelte";
  import Network from "$lib/components/settings/network.svelte";
  import { SETTINGS_TABS, settingsTabOf } from "$lib/components/settings/tabs";
  import TestAddresses from "$lib/components/settings/test-addresses.svelte";
  import Updates from "$lib/components/settings/updates.svelte";
  import { updaterStore } from "$lib/stores/updater.svelte";

  const tab = $derived(settingsTabOf(page.url.searchParams.get("tab")));
</script>

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <HomeCard label="Settings" class="h-full min-h-0 w-60 shrink-0 p-3">
    <h1 class="px-3 pt-2.5 pb-3.5 text-xl font-semibold tracking-tight" data-tauri-drag-region>Settings</h1>
    <nav use:slidingHighlight={{ items: "[data-item]", active: "bg-muted", hover: "bg-foreground/5", radius: "rounded-[14px]", behind: true }} aria-label="Settings" class="flex flex-col gap-0.5">
      {#each SETTINGS_TABS as item (item.id)}
        <a
          href="/settings?tab={item.id}"
          data-item
          data-active={tab === item.id || undefined}
          data-sveltekit-replacestate
          data-sveltekit-keepfocus
          aria-current={tab === item.id ? "page" : undefined}
          class="focus-visible:ring-ring flex h-11 items-center gap-3 rounded-[14px] px-3 text-[13px] font-medium outline-none focus-visible:ring-2"
        >
          <HugeiconsIcon
            icon={item.icon}
            class="size-4.5 shrink-0 transition-colors {tab === item.id ? '' : 'text-muted-foreground'}"
          />
          <span class="flex-1">{item.label}</span>
          {#if item.id === "updates" && updaterStore.available}
            <span class="bg-primary size-2 rounded-full" role="img" aria-label="New version"></span>
          {/if}
        </a>
      {/each}
    </nav>
  </HomeCard>

  <HomeCard
    label={SETTINGS_TABS.find((item) => item.id === tab)?.label ?? "Settings"}
    class="h-full min-h-0 flex-1 overflow-hidden"
  >
    <div class="flex min-h-0 flex-1 flex-col" use:enter={{ key: tab, at: SETTINGS_TABS.findIndex((item) => item.id === tab) }}>
      <!-- A new tab starts at its top. -->
      {#key tab}
        <div class="min-h-0 flex-1 thin-scroll ps-7 pe-5">
          <div class="flex min-h-full flex-col gap-9 py-6">
            {#if tab === "general"}<General />
            {:else if tab === "network"}<Network />
            {:else if tab === "updates"}<Updates />
            {:else if tab === "addresses"}<TestAddresses />
            {:else}<About />{/if}
          </div>
        </div>
      {/key}
    </div>
    <RestartBar />
  </HomeCard>
</div>
