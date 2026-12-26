<script lang="ts">
  import { slidingRows } from "$lib/actions/sliding-highlight";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ArrowRight02Icon,
    ChartColumnIcon,
    InformationCircleIcon,
    Moon02Icon,
  } from "@hugeicons/core-free-icons";
  import { coreGetUsageTotals } from "$lib/core/api";
  import {
    nightHint,
    nightTitle,
    periodKey,
    periodName,
    periodSpan,
    readyOn,
    wrappedPeriods,
  } from "$lib/core/reports";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { formatBytes } from "$lib/utils";
  import { usageView as view, type UsageData } from "../view.svelte";

  let { data }: { data: UsageData } = $props();

  const settings = $derived(settingsStore.settings);
  const periods = $derived(
    wrappedPeriods(data.detail.first_ts, data.at).filter((period) =>
      period.kind === "year" ? settings.wrappedYearly : settings.wrappedMonthly,
    ),
  );

  const NIGHTS = 7;
  let allNights = $state(false);
  const nights = $derived(allNights ? view.nights : view.nights.slice(0, NIGHTS));

  // Finished periods don't change, so each is only added up once.
  $effect(() => {
    const missing = periods.filter(
      (period) => readyOn(period) <= data.at && !view.totals.has(periodKey(period)),
    );
    if (missing.length === 0) return;
    coreGetUsageTotals(missing.map(periodSpan)).then(
      (totals) => (view.totals = new Map([...view.totals, ...missing.map((p, i) => [periodKey(p), totals[i]] as const)])),
      (error) => console.error("Failed to read usage totals:", error),
    );
  });

  const dayText = (date: Date) => date.toLocaleDateString("en-US", { month: "long", day: "numeric" });
</script>

{#snippet row(icon: typeof Moon02Icon, title: string, hint: string, bytes: number | undefined, onclick: (() => void) | null)}
  <button
    type="button"
    disabled={!onclick}
    data-item
    onclick={() => onclick?.()}
    class="focus-visible:ring-ring flex h-14 w-full items-center gap-3 rounded-2xl px-3 text-start text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-inset disabled:pointer-events-none disabled:opacity-50"
  >
    <span class="bg-muted flex size-8 shrink-0 items-center justify-center rounded-[10px]">
      <HugeiconsIcon {icon} class="text-muted-foreground size-4.5" />
    </span>
    <span class="min-w-0 flex-1">
      <span class="block truncate font-medium">{title}</span>
      <span class="text-muted-foreground block truncate text-xs">{hint}</span>
    </span>
    {#if bytes !== undefined}
      <span class="text-muted-foreground shrink-0 tabular-nums">{formatBytes(bytes)}</span>
    {/if}
    <HugeiconsIcon icon={ArrowRight02Icon} class="text-muted-foreground size-4.5 shrink-0" />
  </button>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col">
  <div use:slidingRows class="min-h-0 flex-1 thin-scroll ps-3 pe-1 pb-3">
    <h2 class="text-muted-foreground px-3 pt-1 pb-1.5 text-xs">Your nights</h2>
    {#each nights as night (night.id)}
      {@render row(Moon02Icon, nightTitle(night, data.at), nightHint(night), night.bytes, () =>
        view.openReport({ kind: "night", id: night.id }),
      )}
    {:else}
      <p class="text-muted-foreground px-3 py-3 text-[13px] leading-5">
        {settings.nightReport
          ? "Leave Zeytun on at night. What was online while you were away will be here in the morning."
          : "Night Report is off."}
      </p>
    {/each}
    {#if view.nights.length > nights.length}
      <button
        type="button"
        class="text-muted-foreground hover:text-foreground focus-visible:ring-ring ms-3 h-8 rounded-full text-[13px] outline-none focus-visible:ring-2"
        onclick={() => (allNights = true)}
      >
        Show {view.nights.length - nights.length} more
      </button>
    {/if}

    {#if periods.length > 0}
      <h2 class="text-muted-foreground px-3 pt-4 pb-1.5 text-xs">Wrapped</h2>
      {#each periods as period (periodKey(period))}
        {@const ready = readyOn(period)}
        {@const isReady = ready <= data.at}
        {@const bytes = view.totals.get(periodKey(period))}
        {@const empty = bytes === 0}
        {@render row(
          ChartColumnIcon,
          `Your ${periodName(period, data.at)}`,
          empty ? "Nothing was used" : isReady ? `Ready since ${dayText(ready)}` : `Ready on ${dayText(ready)}`,
          isReady && !empty ? bytes : undefined,
          isReady && !empty ? () => view.openReport({ kind: "wrapped", period }) : null,
        )}
      {/each}
    {/if}
  </div>
  <p class="border-border flex shrink-0 items-center gap-2.5 border-t px-6 py-4 text-[13px]">
    <HugeiconsIcon icon={InformationCircleIcon} class="text-muted-foreground size-4.5 shrink-0" />
    Reports are made on this computer and stay here.
  </p>
</div>
