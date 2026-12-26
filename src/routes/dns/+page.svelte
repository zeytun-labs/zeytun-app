<script lang="ts">
  import { enter } from "$lib/actions/enter";
  import { onMount } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, ArrowRight02Icon, InformationCircleIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import DnsIcon from "$lib/components/dns/dns-icon.svelte";
  import HostForm from "$lib/components/dns/host-form.svelte";
  import HostsTab from "$lib/components/dns/hosts-tab.svelte";
  import LastPanel from "$lib/components/dns/last-panel.svelte";
  import LookupPanel from "$lib/components/dns/lookup-panel.svelte";
  import RowMenu from "$lib/components/dns/row-menu.svelte";
  import RuleForm from "$lib/components/dns/rule-form.svelte";
  import RulePanel from "$lib/components/dns/rule-panel.svelte";
  import RulesTab from "$lib/components/dns/rules-tab.svelte";
  import ServerForm from "$lib/components/dns/server-form.svelte";
  import ServerPanel from "$lib/components/dns/server-panel.svelte";
  import ServersTab from "$lib/components/dns/servers-tab.svelte";
  import SeveralPanel from "$lib/components/dns/several-panel.svelte";
  import { dnsView as view, LAST, type DnsTab, type Panel } from "$lib/components/dns/view.svelte";
  import Way from "$lib/components/dns/way.svelte";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import RestartBar from "$lib/components/restart-bar.svelte";
  import { Button } from "$lib/components/ui/button";
  import * as Tabs from "$lib/components/ui/tabs";
  import { defaultServer, dnsWay, lookupSteps } from "$lib/core/dns";
  import { LOCAL_DNS_SERVER_TAG } from "$lib/core/dns-servers";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";

  const TABS: { id: DnsTab; label: string; search: string; add: string }[] = [
    { id: "servers", label: "Servers", search: "Search DNS servers", add: "Add server" },
    { id: "rules", label: "Rules", search: "Search DNS rules", add: "New rule" },
    { id: "hosts", label: "Local hosts", search: "Search names or addresses", add: "Add name" },
  ];
  const tab = $derived(TABS.find((item) => item.id === view.tab) ?? TABS[0]);
  let query = $state("");
  const clear = () => (query = "");
  function show(next: DnsTab) {
    clear();
    view.open(next);
  }

  onMount(() => {
    // Forms are not kept when you leave the page; the tab is.
    view.open(view.tab);
    profileStore.load().catch((error) => appToast.error(error, { title: "Couldn't load your DNS settings" }));
  });

  // What was opened may belong to another profile now.
  const profileId = $derived(profileStore.profile?.id);
  let shownProfile: string | undefined;
  $effect(() => {
    if (shownProfile && profileId && shownProfile !== profileId) view.open(view.tab);
    shownProfile = profileId;
  });

  const serverOf = (id: string | number) => view.servers.find((server) => server.tag === id);
  const ruleOf = (id: string | number) => view.rules.find((rule) => rule.id === id);
  const hostOf = (id: string | number) => view.hosts.find((host) => host.domain === id);
  /** Nothing opens for a row that is gone. */
  const panel = $derived.by((): Panel | null => {
    const open = view.panel;
    if (!open || open.kind === "new") return open;
    const there =
      view.tab === "servers"
        ? open.id === LOCAL_DNS_SERVER_TAG || serverOf(open.id)
        : view.tab === "rules"
          ? open.id === LAST || ruleOf(open.id)
          : hostOf(open.id);
    return there ? open : null;
  });
  const selected = $derived(panel && "id" in panel ? panel.id : null);

  const mode = $derived(profileStore.outboundMode);
  const steps = $derived(lookupSteps(view.dns, mode));
  const last = $derived(defaultServer(view.dns));
  const goesAround = $derived(mode === "global" && dnsWay(last, view.servers, mode) === "direct");
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && !event.defaultPrevented && view.stopPicking()} />

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <HomeCard label="DNS" class="h-full min-h-0 flex-1 overflow-hidden">
    <div class="flex shrink-0 flex-col gap-3.5 px-6 pt-5 pb-3" data-tauri-drag-region>
      <div class="flex items-center justify-between gap-4" data-tauri-drag-region>
        <h1 class="text-xl font-semibold tracking-tight">DNS</h1>
        <Tabs.Root value={view.tab} onValueChange={(value) => show(value as DnsTab)}>
          <Tabs.List class="h-8.5!" aria-label="What to show">
            {#each TABS as item (item.id)}
              <Tabs.Trigger value={item.id} class="px-3 text-xs">{item.label}</Tabs.Trigger>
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
            aria-label={tab.search}
            placeholder={tab.search}
            class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
          />
        </label>
        <Button
          size="lg"
          disabled={!profileStore.profile}
          onclick={() => {
            view.stopPicking();
            view.panel = { kind: "new" };
          }}
        >
          <HugeiconsIcon icon={Add01Icon} />
          {tab.add}
        </Button>
      </div>
    </div>

    <div data-scroll use:enter={{ key: view.tab, at: TABS.indexOf(tab) }} class="min-h-0 flex-1 thin-scroll ps-3 pe-1 pb-3">
      {#if profileStore.profile}
        {#if view.tab === "servers"}
          <ServersTab {query} {selected} onclear={clear} />
        {:else}
          <RowMenu>
            {#if view.tab === "rules"}
              <RulesTab {query} {selected} onclear={clear} />
            {:else}
              <HostsTab {query} {selected} onclear={clear} />
            {/if}
          </RowMenu>
        {/if}
      {/if}
    </div>

    {#if view.tab === "servers"}
      <div class="border-border shrink-0 border-t px-6 pt-4 pb-5">
        <h2 class="mb-3 text-[13px] font-medium">How a name is looked up</h2>
        <ol class="flex flex-wrap items-center gap-x-2.5 gap-y-2 text-xs">
          {#each steps as step, i (i)}
            {@const goal = i === 0 ? "hosts" : i === 1 ? "rules" : null}
            <li class="flex min-w-0 items-center gap-2.5">
              {#if i > 0}<HugeiconsIcon icon={ArrowRight02Icon} class="text-muted-foreground size-3.5 shrink-0" />{/if}
              {#if goal}
                <button
                  type="button"
                  onclick={() => show(goal)}
                  class="bg-muted hover:bg-muted/70 focus-visible:ring-ring rounded-full px-3 py-1.5 outline-none focus-visible:ring-2"
                >
                  {step}
                </button>
              {:else}
                <span class="truncate rounded-full px-3 py-1.5 {i === steps.length - 1 ? 'bg-primary-tint' : 'bg-muted'}">{step}</span>
              {/if}
            </li>
          {/each}
        </ol>
        {#if goesAround}
          <p class="text-muted-foreground mt-3 text-xs leading-4.5">
            Everything goes through the server, but names are looked up direct.
          </p>
        {/if}
      </div>
    {:else if view.tab === "rules" && profileStore.profile}
      <div class="border-border shrink-0 border-t py-2 ps-3 pe-3.5">
        <button
          type="button"
          aria-current={selected === LAST ? "true" : undefined}
          onclick={() => {
            view.stopPicking();
            view.panel = { kind: "open", id: LAST };
          }}
          class="focus-visible:ring-ring flex h-11 w-full items-center gap-3 rounded-2xl ps-10 pe-3 text-start transition-colors outline-none focus-visible:ring-2 focus-visible:ring-inset {selected ===
          LAST
            ? 'bg-muted'
            : 'hover:bg-muted/50'}"
        >
          <DnsIcon icon={ArrowRight02Icon} />
          <span class="flex min-w-0 flex-1 items-baseline gap-2">
            <span class="truncate text-[13px] font-medium">Everything else</span>
            <span class="text-muted-foreground min-w-0 shrink-[4] truncate text-xs">no rule above matched</span>
          </span>
          <span class="flex max-w-[45%] shrink-0 items-center gap-2 text-[13px]"><Way tag={last} show="server" /></span>
        </button>
      </div>
    {:else if view.hosts.length > 0}
      <p class="text-muted-foreground border-border flex shrink-0 items-center gap-3 border-t px-6 py-4 text-xs">
        <HugeiconsIcon icon={InformationCircleIcon} class="size-4.5 shrink-0" />
        These names come before DNS rules. Only this computer knows them.
      </p>
    {/if}
    <RestartBar />
  </HomeCard>

  <div class="h-full w-[clamp(20rem,34vw,24.5rem)] shrink-0">
    {#if view.picking && view.chosen.length > 0}
      <SeveralPanel />
    {:else if !panel}
      <LookupPanel />
    {:else if view.tab === "servers"}
      {#if panel.kind === "new"}
        <ServerForm />
      {:else}
        {@const server = serverOf(panel.id) ?? null}
        {#key `${panel.kind} ${panel.id}`}
          {#if panel.kind === "edit" && server}<ServerForm {server} />{:else}<ServerPanel {server} />{/if}
        {/key}
      {/if}
    {:else if view.tab === "rules"}
      {#if panel.kind === "new"}
        <RuleForm />
      {:else if panel.id === LAST}
        <LastPanel />
      {:else}
        {@const rule = ruleOf(panel.id)}
        {#if rule}
          {#key `${panel.kind} ${rule.id}`}
            {#if panel.kind === "edit"}<RuleForm {rule} />{:else}<RulePanel {rule} />{/if}
          {/key}
        {/if}
      {/if}
    {:else if panel.kind === "new"}
      <HostForm />
    {:else}
      {@const host = hostOf(panel.id)}
      {#if host}
        {#key `${host.domain} ${host.addresses.join()}`}<HostForm {host} />{/key}
      {/if}
    {/if}
  </div>
</div>
