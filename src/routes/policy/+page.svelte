<script lang="ts">
  import { enter } from "$lib/actions/enter";
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Add01Icon,
    DashboardSpeed02Icon,
    InformationCircleIcon,
    ReloadIcon,
    Search01Icon,
  } from "@hugeicons/core-free-icons";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import RestartBar from "$lib/components/restart-bar.svelte";
  import SideColumn from "$lib/components/side-column.svelte";
  import AddServer from "$lib/components/servers/add-server.svelte";
  import GroupForm from "$lib/components/servers/group-form.svelte";
  import GroupPanel from "$lib/components/servers/group-panel.svelte";
  import GroupsTab from "$lib/components/servers/groups-tab.svelte";
  import RowMenu from "$lib/components/servers/row-menu.svelte";
  import ServerForm from "$lib/components/servers/server-form.svelte";
  import ServerPanel from "$lib/components/servers/server-panel.svelte";
  import ServersTab from "$lib/components/servers/servers-tab.svelte";
  import SharePanel from "$lib/components/servers/share-panel.svelte";
  import SubscriptionChanges from "$lib/components/servers/subscription-changes.svelte";
  import SubscriptionDelete from "$lib/components/servers/subscription-delete.svelte";
  import SubscriptionForm from "$lib/components/servers/subscription-form.svelte";
  import SubscriptionPanel from "$lib/components/servers/subscription-panel.svelte";
  import SubscriptionsTab from "$lib/components/servers/subscriptions-tab.svelte";
  import {
    serversView as view,
    type Panel,
    type ServersTab as Tab,
  } from "$lib/components/servers/view.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import * as Tabs from "$lib/components/ui/tabs";
  import { useLivePicks } from "$lib/composables/use-live-picks.svelte";
  import { coreProxyCreate, coreUpdateProxy } from "$lib/core/api";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { currentServer } from "$lib/core/current-server";
  import { readPasted } from "$lib/core/server-view";
  import type { ProxyServerConfig } from "$lib/core/types";
  import { latencyStore } from "$lib/stores/latency.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { appToast } from "$lib/toast";

  const picks = useLivePicks();
  let query = $state("");

  onMount(() => {
    // Forms are not kept when you leave the page; the tab is.
    const wanted = page.url.searchParams.get("tab");
    const add = page.url.searchParams.get("add");
    if (add !== null) view.open("servers", { kind: add === "hand" ? "server-new" : "server-add" });
    else view.open(wanted === "subscriptions" ? "subscriptions" : view.tab);
    void (async () => {
      try {
        await profileStore.load();
        await Promise.all([latencyStore.fetchLatenciesOnLoad(), subscriptionsStore.load()]);
      } catch (error) {
        appToast.error(error, { title: "Couldn't load your servers" });
      }
    })();
  });

  $effect(() => {
    const id = profileStore.activeProfileId;
    if (id && id !== subscriptionsStore.activeProfileId) void subscriptionsStore.load(id);
  });

  /** The server traffic leaves through right now. */
  const used = $derived(currentServer(profileStore.profile, picks.live)?.proxy?.tag);
  const proxyOf = (tag: string) => profileStore.proxies.find((p) => p.tag === tag);
  const policyOf = (tag: string) => profileStore.profile?.policies.find((p) => p.tag === tag);
  const sourceOf = (id: string) => subscriptionsStore.sources.find((s) => s.id === id);

  function firstOf(tab: Tab): Panel | null {
    if (tab === "groups") return { kind: "group", tag: DEFAULT_POLICY_TAG };
    if (tab === "subscriptions") {
      const id = subscriptionsStore.sources[0]?.id;
      return id ? { kind: "subscription", id } : null;
    }
    const servers = profileStore.proxies.filter((p) => p.protocol !== "chain");
    const first =
      servers.find((p) => p.tag === used) ??
      servers.find((p) => !view.filter || p.source_id === view.filter) ??
      servers[0];
    return first ? { kind: "server", tag: first.tag } : null;
  }

  /** What was opened may be gone by now: deleted, or another profile. */
  function stillThere(panel: Panel): boolean {
    if ("tag" in panel) return !!(proxyOf(panel.tag) ?? policyOf(panel.tag));
    if ("id" in panel) return !!sourceOf(panel.id);
    return true;
  }
  const panel = $derived(view.panel && stillThere(view.panel) ? view.panel : firstOf(view.tab));
  const selected = $derived(!panel ? null : "tag" in panel ? panel.tag : "id" in panel ? panel.id : null);

  function add() {
    view.panel =
      view.tab === "groups"
        ? { kind: "group-new" }
        : view.tab === "subscriptions"
          ? { kind: "subscription-add" }
          : { kind: "server-add" };
  }

  function handlePaste(event: ClipboardEvent) {
    const target = event.target as HTMLElement;
    if (target.closest?.("input, textarea, [contenteditable]")) return;
    const text = event.clipboardData?.getData("text/plain").trim();
    if (!text) return;
    event.preventDefault();
    const { items } = readPasted(text);
    if (items.length === 0) {
      appToast.warning("There is no server or subscription link in what you pasted");
      return;
    }
    view.open("servers", { kind: "server-add", text });
  }

  async function saveServer(config: ProxyServerConfig, title: string) {
    const editing = panel?.kind === "server-edit" ? panel.tag : null;
    let tag = editing ?? "";
    const saved = await view.run("Couldn't save the server", async () => {
      if (editing) await coreUpdateProxy({ tag: editing, title: title || undefined, config });
      else tag = (await coreProxyCreate({ title: title || "New server", config })).tag;
      await profileStore.refresh();
    });
    if (saved) {
      if (!editing) view.filter = null;
      view.panel = { kind: "server", tag };
    }
  }

  const TABS: { id: Tab; label: string; search: string }[] = [
    { id: "groups", label: "Groups", search: "Search groups" },
    { id: "servers", label: "Servers", search: "Search servers" },
    { id: "subscriptions", label: "Subscriptions", search: "Search subscriptions" },
  ];
</script>

<svelte:window onpaste={handlePaste} />

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <HomeCard label="Servers" class="h-full min-h-0 flex-1 overflow-hidden">
    <div class="flex shrink-0 flex-col gap-3.5 px-6 pt-5 pb-3" data-tauri-drag-region>
      <div class="flex items-center justify-between gap-4" data-tauri-drag-region>
        <h1 class="text-xl font-semibold tracking-tight">Servers</h1>
        <Tabs.Root
          value={view.tab}
          onValueChange={(value) => {
            query = "";
            view.open(value as Tab);
          }}
        >
          <Tabs.List class="h-8.5!" aria-label="What to show">
            {#each TABS as tab (tab.id)}
              <Tabs.Trigger value={tab.id} class="px-3 text-xs">{tab.label}</Tabs.Trigger>
            {/each}
          </Tabs.List>
        </Tabs.Root>
      </div>
      <div class="flex items-center gap-2.5">
        <label
          class="bg-background border-border focus-within:border-ring flex h-9.5 min-w-0 flex-1 items-center gap-2.5 rounded-full border px-3.5"
        >
          <HugeiconsIcon icon={Search01Icon} class="text-muted-foreground size-4 shrink-0" />
          <input
            bind:value={query}
            aria-label={TABS.find((tab) => tab.id === view.tab)?.search}
            placeholder={TABS.find((tab) => tab.id === view.tab)?.search}
            class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
          />
        </label>
        {#if view.tab === "subscriptions"}
          <Button
            variant="secondary"
            size="lg"
            disabled={subscriptionsStore.refreshingAll || subscriptionsStore.sources.length === 0}
            onclick={() => void view.updateAllSubscriptions()}
          >
            {#if subscriptionsStore.refreshingAll}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={ReloadIcon} />{/if}
            {subscriptionsStore.refreshingAll ? "Updating" : "Update all"}
          </Button>
        {:else}
          <Button
            variant="secondary"
            size="lg"
            title={profileStore.isRunning ? undefined : "Turn Zeytun on to test"}
            disabled={latencyStore.testingAll || !profileStore.isRunning || profileStore.proxies.length === 0}
            onclick={() => void view.testAll()}
          >
            {#if latencyStore.testingAll}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={DashboardSpeed02Icon} />{/if}
            {latencyStore.testingAll ? "Testing" : "Test all"}
          </Button>
        {/if}
        <Button size="lg" onclick={add}>
          <HugeiconsIcon icon={Add01Icon} />
          {view.tab === "groups" ? "New group" : "Add"}
        </Button>
      </div>
    </div>

    <div use:enter={{ key: view.tab, at: TABS.findIndex((tab) => tab.id === view.tab) }} class="min-h-0 flex-1 thin-scroll ps-3 pe-1 pb-3">
      <RowMenu>
        {#if view.tab === "groups"}
          <GroupsTab {query} {selected} live={picks.live} />
        {:else if view.tab === "servers"}
          <ServersTab {query} {selected} {used} />
        {:else}
          <SubscriptionsTab {query} {selected} />
        {/if}
      </RowMenu>
    </div>

    {#if view.tab === "subscriptions" && subscriptionsStore.sources.length > 0}
      <p class="text-muted-foreground border-border flex shrink-0 items-center gap-3 border-t px-6 py-4 text-xs">
        <HugeiconsIcon icon={InformationCircleIcon} class="size-4.5 shrink-0" />
        A subscription is a link from your provider. It fills your server list and keeps it up to date.
      </p>
    {/if}
    <RestartBar />
  </HomeCard>

  <SideColumn open={!!panel}>
    {#if panel}
      {#if panel.kind === "group-new"}
        <GroupForm />
      {:else if panel.kind === "server-add"}
        <AddServer initial={panel.text} />
      {:else if panel.kind === "server-new"}
        <ServerForm
          mode="create"
          saving={view.busy}
          onSave={saveServer}
          onback={() => (view.panel = { kind: "server-add" })}
          onclose={() => (view.panel = null)}
        />
      {:else if panel.kind === "subscription-add"}
        <SubscriptionForm initialUrl={panel.url} />
      {:else if "tag" in panel}
        {@const proxy = proxyOf(panel.tag)}
        {@const policy = policyOf(panel.tag)}
        {@const tag = panel.tag}
        {#key `${panel.kind} ${tag}`}
          {#if panel.kind === "group-edit"}
            <GroupForm {policy} chain={policy ? null : proxy} />
          {:else if policy || proxy?.protocol === "chain"}
            <GroupPanel {policy} chain={policy ? null : proxy} live={picks.live} />
          {:else if proxy && (panel.kind === "server-edit" || panel.kind === "server-copy")}
            <ServerForm
              mode={panel.kind === "server-edit" ? "edit" : "copy"}
              {proxy}
              saving={view.busy}
              onSave={saveServer}
              onclose={() => (view.panel = { kind: "server", tag })}
            />
          {:else if proxy && panel.kind === "server-share"}
            <SharePanel title={proxy.title} serverTag={tag} onclose={() => (view.panel = { kind: "server", tag })} />
          {:else if proxy}
            <ServerPanel {proxy} live={picks.live} />
          {/if}
        {/key}
      {:else}
        {@const source = sourceOf(panel.id)}
        {@const id = panel.id}
        {#if source}
          {#key `${panel.kind} ${id}`}
            {#if panel.kind === "subscription-edit"}
              <SubscriptionForm {source} />
            {:else if panel.kind === "subscription-changes"}
              <SubscriptionChanges {source} />
            {:else if panel.kind === "subscription-delete"}
              <SubscriptionDelete {source} />
            {:else if panel.kind === "subscription-share"}
              <SharePanel
                title={source.settings.name}
                url={source.settings.url}
                onclose={() => (view.panel = { kind: "subscription", id })}
              />
            {:else}
              <SubscriptionPanel {source} />
            {/if}
          {/key}
        {/if}
      {/if}
    {/if}
  </SideColumn>
</div>
