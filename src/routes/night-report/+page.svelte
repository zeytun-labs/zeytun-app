<script lang="ts">
  // The "Good morning" message, in its own small window.
  import { onMount, tick } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Cancel01Icon, Moon02Icon } from "@hugeicons/core-free-icons";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import { Button } from "$lib/components/ui/button";
  import { nightReportClose, nightReportGet, nightReportPresent } from "$lib/core/api";
  import { appTitle } from "$lib/core/connections";
  import { clockText } from "$lib/core/reports";
  import type { NightDetail } from "$lib/core/types";
  import { totalOf } from "$lib/core/usage-month";
  import { themePreference } from "$lib/theme.svelte";
  import { formatBytes } from "$lib/utils";

  let night = $state.raw<NightDetail | null>(null);
  const top = $derived(night?.list.find((app) => app.name));
  const hour = new Date().getHours();

  onMount(() => {
    themePreference.init();
    void (async () => {
      try {
        night = await nightReportGet();
        if (!night) return void nightReportClose(false);
        await tick();
        await nightReportPresent();
      } catch (error) {
        console.error("Failed to show the night:", error);
        void nightReportClose(false);
      }
    })();
  });

  const close = (open: boolean) => void nightReportClose(open);
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && close(false)} />

{#snippet fact(value: string | number, label: string)}
  <!-- As wide as its words need, so a size is never cut. -->
  <div class="bg-background min-w-0 flex-auto rounded-[20px] px-4 py-3">
    <div class="truncate text-[22px] leading-7 font-semibold tracking-tight tabular-nums">{value}</div>
    <div class="text-muted-foreground truncate text-xs">{label}</div>
  </div>
{/snippet}

{#if night}
  <!-- The window is a little bigger than the card, for its shadow. -->
  <div class="text-foreground h-screen w-screen overflow-hidden p-4 font-sans antialiased select-none">
    <section
      aria-label="Night Report"
      class="bg-card border-border animate-in fade-in slide-in-from-top-2 flex flex-col gap-4 rounded-[28px] border p-5.5 shadow-[0_6px_14px_rgb(0_0_0/0.28)] duration-300"
    >
      <header class="flex items-center gap-3.5">
        <span class="bg-muted flex size-10 shrink-0 items-center justify-center rounded-xl">
          <HugeiconsIcon icon={Moon02Icon} class="text-muted-foreground size-5.5" />
        </span>
        <div class="min-w-0 flex-1">
          <h1 class="text-xl leading-7 font-semibold tracking-tight">{hour < 12 ? "Good morning" : "Welcome back"}</h1>
          <p class="text-muted-foreground text-[13px] tabular-nums">
            You were away from {clockText(night.started_at)} to {clockText(night.ended_at)}
          </p>
        </div>
        <Button variant="ghost" size="icon-sm" class="-me-1.5 self-start" aria-label="Close" onclick={() => close(false)}>
          <HugeiconsIcon icon={Cancel01Icon} />
        </Button>
      </header>
      <div class="flex gap-2.5">
        {@render fact(night.apps, night.apps === 1 ? "app online" : "apps online")}
        {@render fact(night.sites, night.sites === 1 ? "site" : "sites")}
        {@render fact(formatBytes(night.bytes).toString(), "used")}
      </div>
      {#if top}
        <div class="bg-background flex items-center gap-3 rounded-[20px] px-4 py-3">
          <ProcessIcon name={top.name} class="size-6.5 shrink-0" />
          <div class="min-w-0 flex-1">
            <p class="truncate text-[13px] leading-4.5 font-medium">{appTitle(top.name)} used the most</p>
            <p class="text-muted-foreground truncate text-xs tabular-nums">
              {formatBytes(totalOf(top))}, mostly around {clockText(night.started_at + top.peak * night.slot_secs)}
            </p>
          </div>
        </div>
      {/if}
      <div class="flex gap-2.5">
        <Button variant="secondary" size="lg" class="flex-1" onclick={() => close(false)}>Not now</Button>
        <Button size="lg" class="flex-1" onclick={() => close(true)}>See the report</Button>
      </div>
    </section>
  </div>
{/if}
