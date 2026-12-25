<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, Cancel01Icon, EthernetPortIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import * as ContextMenu from "$lib/components/ui/context-menu";
  import type { AppRow } from "$lib/core/connections";
  import { countOf } from "$lib/core/server-view";
  import { powerStore } from "$lib/stores/power.svelte";
  import { formatBytes, formatSpeed } from "$lib/utils";
  import ListMenu from "./list-menu.svelte";
  import Rows from "./rows.svelte";
  import { activityView as view, ruleForApp } from "./view.svelte";

  let {
    all,
    ready,
    failed,
    selected,
  }: { all: AppRow[]; ready: boolean; failed: boolean; selected: string | null } = $props();

  const words = $derived(view.query.trim().toLowerCase());
  const items = $derived(all.filter((app) => !words || app.title.toLowerCase().includes(words)));
</script>

{#if all.length === 0}
  {#if failed}
    <Nothing icon={EthernetPortIcon} title="Couldn't read your apps" text="Zeytun tries again by itself." />
  {:else if ready}
    <Nothing
      icon={EthernetPortIcon}
      title={view.period === "today" ? "No app was online today" : "No app was online this month"}
      text={powerStore.isOn
        ? "Apps appear here as soon as they go online."
        : "Turn Zeytun on to see what your apps use."}
    />
  {/if}
{:else if items.length === 0}
  <Nothing
    icon={Search01Icon}
    title="Nothing matches “{view.query.trim()}”"
    action="Clear search"
    onclick={() => (view.query = "")}
  />
{:else}
  <ListMenu>
    <Rows {items} id={(app) => app.name} rowHeight={56} label="Apps" {selected} onselect={(name) => (view.app = name)}>
      {#snippet row(app)}
        {@const speed = app.up + app.down}
        <ProcessIcon name={app.name} path={app.path} class="size-7 shrink-0" />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-[13px] font-medium">{app.title}</span>
          <span class="text-muted-foreground block truncate text-xs">
            {app.open.length > 0 ? countOf(app.open.length, "connection") : "No connections"}
          </span>
        </span>
        <span class="shrink-0 text-end text-[13px] tabular-nums {speed > 0 ? '' : 'text-muted-foreground'}">
          {speed > 0 ? formatSpeed(speed) : "Idle"}
        </span>
        <span class="w-21 shrink-0 text-end text-[13px] font-medium tabular-nums">
          {formatBytes(app.server + app.direct)}
        </span>
      {/snippet}
    </Rows>
    {#snippet menu(name)}
      {@const app = all.find((item) => item.name === name)}
      {#if app}
        {@const match = ruleForApp(app.name, app.path)}
        <ContextMenu.Item onclick={() => view.showConnections(app.name)}>
          <HugeiconsIcon icon={EthernetPortIcon} />
          Show its connections
        </ContextMenu.Item>
        <ContextMenu.Item disabled={!match} onclick={() => match && view.newRule(match)}>
          <HugeiconsIcon icon={Add01Icon} />
          New rule
        </ContextMenu.Item>
        <ContextMenu.Separator />
        <ContextMenu.Item
          variant="destructive"
          disabled={app.open.length === 0}
          onclick={() => void view.close(app.open)}
        >
          <HugeiconsIcon icon={Cancel01Icon} />
          Close its connections
        </ContextMenu.Item>
      {/if}
    {/snippet}
  </ListMenu>
{/if}
