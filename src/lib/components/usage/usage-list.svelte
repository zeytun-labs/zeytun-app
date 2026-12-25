<script lang="ts">
  import { Search01Icon } from "@hugeicons/core-free-icons";
  import Rows from "$lib/components/activity/rows.svelte";
  import SiteIcon from "$lib/components/activity/site-icon.svelte";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import { changeText, daysSoFar } from "$lib/core/usage-month";
  import { formatBytes } from "$lib/utils";
  import Sparkline from "./sparkline.svelte";
  import SplitBar from "./split-bar.svelte";
  import { usageView as view, type UsageData, type UsageList, type UsageRow } from "./view.svelte";
  import WayIcon from "./way-icon.svelte";

  let {
    tab,
    data,
    all,
    selected,
  }: { tab: UsageList; data: UsageData; all: UsageRow[]; selected: string | null } = $props();

  const words = $derived(view.query.trim().toLowerCase());
  const items = $derived(words ? all.filter((row) => row.title.toLowerCase().includes(words)) : all);
  const top = $derived(all.reduce((most, row) => Math.max(most, row.server + row.direct), 0));
  const days = $derived(daysSoFar(data.month, data.at));
</script>

{#if items.length === 0}
  <Nothing
    icon={Search01Icon}
    title="Nothing matches “{view.query.trim()}”"
    action="Clear search"
    onclick={() => (view.query = "")}
  />
{:else}
  <Rows
    {items}
    id={(row) => row.id}
    rowHeight={58}
    label={tab === "apps" ? "Apps" : tab === "sites" ? "Sites" : "Groups"}
    {selected}
    onselect={(id) => (view.picked[tab] = id)}
  >
    {#snippet row(item)}
      {#if tab === "apps"}
        <ProcessIcon name={item.id} class="size-7 shrink-0" />
      {:else if item.way}
        <WayIcon way={item.way} />
      {:else}
        <SiteIcon site={item.id} />
      {/if}
      <span class="min-w-0 flex-1">
        <span class="mb-1.5 block truncate text-[13px] leading-4.5 font-medium">{item.title}</span>
        <SplitBar server={item.server} direct={item.direct} {top} />
      </span>
      <Sparkline values={item.days.slice(0, days)} />
      {#if data.comparable}
        <span class="text-muted-foreground w-21 shrink-0 text-end text-xs">
          {changeText(item.server + item.direct, item.before)}
        </span>
      {/if}
      <span class="w-18 shrink-0 text-end text-[13px] font-medium tabular-nums">
        {formatBytes(item.server + item.direct)}
      </span>
    {/snippet}
  </Rows>
{/if}
