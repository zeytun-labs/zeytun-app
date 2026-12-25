<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, Cancel01Icon, EthernetPortIcon, GlobeIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Dot from "$lib/components/rules/dot.svelte";
  import Nothing from "$lib/components/rules/nothing.svelte";
  import { placeName } from "$lib/components/rules/places";
  import * as ContextMenu from "$lib/components/ui/context-menu";
  import { ageText, appTitle, siteMatch, siteOf } from "$lib/core/connections";
  import type { ConnDto } from "$lib/core/types";
  import { powerStore } from "$lib/stores/power.svelte";
  import { formatBytes } from "$lib/utils";
  import ListMenu from "./list-menu.svelte";
  import Rows from "./rows.svelte";
  import { activityView as view, ruleForApp } from "./view.svelte";

  let {
    items,
    now,
    selected,
  }: { items: ConnDto[]; now: number; selected: string | null } = $props();

  const EMPTY = { open: "Nothing is connected", closed: "Nothing has closed yet", blocked: "Nothing was blocked" };
</script>

{#if items.length > 0}
  <ListMenu>
    <Rows
      {items}
      id={(conn) => conn.id}
      rowHeight={44}
      label="Connections"
      {selected}
      onselect={(id) => (view.connection = id)}
    >
      {#snippet row(conn)}
        {@const site = siteOf(conn)}
        <ProcessIcon name={conn.processName} path={conn.processPath} class="size-5.5 shrink-0" />
        <span class="flex min-w-0 flex-1 items-baseline gap-2">
          <span class="truncate text-[13px] font-medium" title={site}>{site}</span>
          <span class="text-muted-foreground min-w-0 shrink-[4] truncate text-xs">{appTitle(conn.processName)}</span>
        </span>
        <span class="flex w-29 min-w-0 shrink-0 items-center gap-2 text-[13px]">
          <Dot to={conn.policy} />
          <span class="truncate" title={placeName(conn.route)}>{placeName(conn.route)}</span>
        </span>
        <span class="w-16 shrink-0 text-end text-[13px] tabular-nums">
          {formatBytes(conn.upBytes + conn.downBytes)}
        </span>
        <span class="text-muted-foreground w-12 shrink-0 text-end text-xs tabular-nums">
          {ageText(conn.endedAt ?? conn.createdAt, now)}
        </span>
      {/snippet}
    </Rows>
    {#snippet menu(id)}
      {@const conn = items.find((item) => item.id === id)}
      {#if conn}
        {@const app = ruleForApp(conn.processName, conn.processPath)}
        <ContextMenu.Item onclick={() => view.newRule(siteMatch(siteOf(conn)))}>
          <HugeiconsIcon icon={GlobeIcon} />
          New rule for this website
        </ContextMenu.Item>
        <ContextMenu.Item disabled={!app} onclick={() => app && view.newRule(app)}>
          <HugeiconsIcon icon={Add01Icon} />
          New rule for {appTitle(conn.processName)}
        </ContextMenu.Item>
        {#if view.only !== conn.processName}
          <ContextMenu.Item onclick={() => (view.only = conn.processName)}>
            <HugeiconsIcon icon={EthernetPortIcon} />
            Only show {appTitle(conn.processName)}
          </ContextMenu.Item>
        {/if}
        {#if conn.status === "active"}
          <ContextMenu.Separator />
          <ContextMenu.Item variant="destructive" onclick={() => void view.close([conn.id])}>
            <HugeiconsIcon icon={Cancel01Icon} />
            Close connection
          </ContextMenu.Item>
        {/if}
      {/if}
    {/snippet}
  </ListMenu>
{:else if view.query.trim()}
  <Nothing
    icon={Search01Icon}
    title="Nothing matches “{view.query.trim()}”"
    action="Clear search"
    onclick={() => (view.query = "")}
  />
{:else if view.loaded}
  <Nothing
    icon={EthernetPortIcon}
    title={EMPTY[view.kind]}
    text={view.only
      ? `Only ${appTitle(view.only)} is shown.`
      : powerStore.isOn
        ? "Connections appear here as soon as an app goes online."
        : "Turn Zeytun on to see what is connected."}
    action={view.only ? "Show all apps" : undefined}
    onclick={() => (view.only = null)}
  />
{/if}
