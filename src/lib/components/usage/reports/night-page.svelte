<script lang="ts">
  import SideColumn from "$lib/components/side-column.svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, ArrowLeft02Icon, ArrowRight02Icon, Share08Icon, Moon02Icon } from "@hugeicons/core-free-icons";
  import { ruleForApp } from "$lib/components/activity/view.svelte";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { nightReportGet } from "$lib/core/api";
  import { appTitle } from "$lib/core/connections";
  import {
    clockText,
    findings,
    nightCard,
    nightLine,
    nightTitle,
    onlineText,
    whenText,
    type Finding,
  } from "$lib/core/reports";
  import type { NightDetail } from "$lib/core/types";
  import { totalOf } from "$lib/core/usage-month";
  import { dashboardStore } from "$lib/stores/dashboardStore.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { formatBytes } from "$lib/utils";
  import LineChart from "../line-chart.svelte";
  import { usageView as view } from "../view.svelte";
  import Share from "./share.svelte";

  let { id }: { id: number } = $props();

  const now = new Date();
  let night = $state.raw<NightDetail | null>(null);
  let missing = $state(false);
  let sharing = $state(false);
  $effect(() => {
    let cancelled = false;
    night = null;
    missing = false;
    sharing = false;
    nightReportGet(id).then(
      (next) => {
        if (cancelled) return;
        night = next;
        missing = !next;
      },
      (error) => {
        console.error("Failed to read the night:", error);
        if (!cancelled) missing = true;
      },
    );
    return () => (cancelled = true);
  });

  const line = $derived(night ? nightLine(night) : null);
  const peak = $derived(line ? line.values.indexOf(Math.max(...line.values)) : 0);
  const timeAt = (i: number) => clockText((night?.started_at ?? 0) + i * (line?.step ?? 0));
  const axis = $derived.by(() => {
    if (!night || !line) return [];
    const last = line.values.length - 1;
    const middle = [peak].filter((i) => i > last * 0.15 && i < last * 0.85);
    return [
      { at: 0, text: clockText(night.started_at) },
      ...middle.map((at) => ({ at, text: timeAt(at) })),
      { at: last, text: clockText(night.ended_at) },
    ];
  });
  const found = $derived(night ? findings(night, profileStore.profile) : []);
  const most = $derived(night ? Math.max(1, ...night.list.map(totalOf)) : 1);

  const pathOf = (name: string) => dashboardStore.processes.find((app) => app.name === name)?.path ?? "";
  function act(item: Finding) {
    const match = ruleForApp(item.app, pathOf(item.app));
    if (match) view.newRule(match, item.action === "direct" ? "direct" : undefined);
  }
</script>

{#snippet fact(value: string | number, label: string)}
  <!-- As wide as its words need, so a size is never cut. -->
  <div class="bg-background min-w-0 flex-auto rounded-[20px] px-4 py-3">
    <div class="truncate text-[22px] leading-7 font-semibold tracking-tight tabular-nums">{value}</div>
    <div class="text-muted-foreground truncate text-xs">{label}</div>
  </div>
{/snippet}

{#if sharing && night}
  {@const detail = night}
  <Share
    title="Share {nightTitle(night, now).replace(/^L/, 'l')}"
    make={(names) => [nightCard(detail, now, names)]}
    withSites={false}
    onclose={() => (sharing = false)}
  />
{:else}
  <div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
    <HomeCard label="Night Report" class="h-full min-h-0 flex-1 overflow-hidden">
      <div class="flex shrink-0 items-center gap-3 px-6 pt-5 pb-3" data-tauri-drag-region>
        <Button variant="secondary" size="icon-lg" aria-label="Back to reports" onclick={() => view.openReport(null)}>
          <HugeiconsIcon icon={ArrowLeft02Icon} />
        </Button>
        <h1 class="text-xl font-semibold tracking-tight whitespace-nowrap">{night ? nightTitle(night, now) : "Night Report"}</h1>
        {#if night}
          <span class="text-muted-foreground ms-auto truncate text-[13px] tabular-nums">
            {new Date(night.ended_at * 1000).toLocaleDateString("en-US", {
              weekday: "short",
              month: "long",
              day: "numeric",
            })}, {clockText(night.started_at)} to {clockText(night.ended_at)}
          </span>
        {/if}
      </div>
      <div class="flex min-h-0 flex-1 flex-col gap-5 thin-scroll ps-6 pe-4 pb-6">
        {#if night && line}
          <p class="max-w-[20em] text-[clamp(1.6rem,4.2vh,2.1rem)] leading-[1.08] font-semibold tracking-tight text-balance">
            Your computer was online for {onlineText(night)} without you
          </p>
          <div class="flex shrink-0 gap-2.5">
            {@render fact(night.apps, night.apps === 1 ? "app online" : "apps online")}
            {@render fact(night.sites, night.sites === 1 ? "site" : "sites")}
            {@render fact(formatBytes(night.bytes).toString(), "used")}
            {@render fact(night.new_apps.length, night.new_apps.length === 1 ? "new app" : "new apps")}
          </div>
          <LineChart
            title="Through the night"
            values={line.values}
            label={timeAt}
            {axis}
            rest={peak}
            mark
            direct={night.list.reduce((sum, app) => sum + app.direct_bytes - app.proxy_bytes, 0) > 0}
            height={168}
          />
          <div>
            <h2 class="mb-1 text-[13px] font-medium">Who stayed up</h2>
            <ul>
              {#each night.list.slice(0, 12) as app (app.name)}
                <li class="flex h-10 items-center gap-3 text-[13px]">
                  <ProcessIcon name={app.name} path={pathOf(app.name)} class="size-5.5 shrink-0" />
                  <span class="min-w-0 flex-1 truncate">
                    <span class="font-medium">{appTitle(app.name)}</span>
                    <span class="text-muted-foreground ms-1.5 tabular-nums">{whenText(app, night)}</span>
                  </span>
                  <span class="bg-muted flex h-2 w-[24%] shrink-0 overflow-hidden rounded-full" aria-hidden="true">
                    <span class="bg-chart-1" style:width="{(app.proxy_bytes / most) * 100}%"></span>
                    <span class="bg-chart-2" style:width="{(app.direct_bytes / most) * 100}%"></span>
                  </span>
                  <span class="w-18 shrink-0 text-end font-medium tabular-nums">{formatBytes(totalOf(app))}</span>
                </li>
              {/each}
            </ul>
          </div>
        {:else if missing}
          <Nothing icon={Moon02Icon} title="Couldn't read this night" action="Back" onclick={() => view.openReport(null)} />
        {/if}
      </div>
    </HomeCard>

    <SideColumn open={!!night}>
        <Panel
          title="Worth a look"
          subtitle={found.length === 0
            ? "Nothing unusual"
            : `${["One thing", "Two things", "Three things"][found.length - 1]} from the night`}
        >
          {#each found as item (item.app)}
            <div class="bg-background flex flex-col gap-3 rounded-[20px] p-4">
              <div class="flex items-center gap-3">
                <ProcessIcon name={item.app} path={pathOf(item.app)} class="size-7 shrink-0" />
                <div class="min-w-0 flex-1">
                  <p class="text-[13px] leading-4.5 font-medium">{item.title}</p>
                  <p class="text-muted-foreground text-xs break-words">{item.text}</p>
                </div>
              </div>
              {#if ruleForApp(item.app, pathOf(item.app))}
                <Button variant="secondary" size="lg" class="min-w-0" onclick={() => act(item)}>
                  <HugeiconsIcon icon={item.action === "direct" ? ArrowRight02Icon : Add01Icon} />
                  <span class="truncate">
                    {item.action === "direct" ? `Send ${appTitle(item.app)} direct` : "Make a rule"}
                  </span>
                </Button>
              {:else}
                <p class="text-muted-foreground text-xs">Open the app to make a rule for it.</p>
              {/if}
            </div>
          {:else}
            <p class="text-muted-foreground text-[13px] leading-5">
              No new apps, and nothing used much of your server data.
            </p>
          {/each}
          {#snippet footer()}
            <Button size="lg" onclick={() => (sharing = true)}>
              <HugeiconsIcon icon={Share08Icon} />
              Share
            </Button>
          {/snippet}
        </Panel>
    </SideColumn>
  </div>
{/if}
