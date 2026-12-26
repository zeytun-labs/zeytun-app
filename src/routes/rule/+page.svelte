<script lang="ts">
  import SideColumn from "$lib/components/side-column.svelte";
  import { slidingChips } from "$lib/actions/sliding-highlight";
  import { enter } from "$lib/actions/enter";
  import { onMount } from "svelte";
  import { afterNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, InformationCircleIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import RestartBar from "$lib/components/restart-bar.svelte";
  import Place from "$lib/components/rules/place.svelte";
  import RowMenu from "$lib/components/rules/row-menu.svelte";
  import RuleForm from "$lib/components/rules/rule-form.svelte";
  import RuleIcon from "$lib/components/rules/rule-icon.svelte";
  import RulePanel from "$lib/components/rules/rule-panel.svelte";
  import RulesTab from "$lib/components/rules/rules-tab.svelte";
  import SetForm from "$lib/components/rules/set-form.svelte";
  import SetPanel from "$lib/components/rules/set-panel.svelte";
  import SetsTab from "$lib/components/rules/sets-tab.svelte";
  import SeveralPanel from "$lib/components/rules/several-panel.svelte";
  import TempTab from "$lib/components/rules/temp-tab.svelte";
  import WherePanel from "$lib/components/rules/where-panel.svelte";
  import { rulesView as view, type Panel, type RulesTab as Tab } from "$lib/components/rules/view.svelte";
  import { Button } from "$lib/components/ui/button";
  import * as Tabs from "$lib/components/ui/tabs";
  import { useLivePicks } from "$lib/composables/use-live-picks.svelte";
  import { corePruneExpiredTempRules, coreSetMode } from "$lib/core/api";
  import { countWhere, type Where } from "$lib/core/rules";
  import { latencyStore } from "$lib/stores/latency.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";

  const picks = useLivePicks();
  let query = $state("");
  let where = $state<Where | null>(null);
  let now = $state(Date.now());

  const TABS: { id: Tab; label: string; search: string; add: string }[] = [
    { id: "rules", label: "Always on", search: "Search rules", add: "New rule" },
    { id: "temp", label: "Temporary", search: "Search rules", add: "New rule" },
    { id: "rulesets", label: "Rule sets", search: "Search rule sets", add: "Add rule set" },
  ];
  const tab = $derived(TABS.find((item) => item.id === view.tab) ?? TABS[0]);

  function show(next: Tab, panel: Panel | null = null) {
    clear();
    view.open(next, panel);
  }
  function clear() {
    query = "";
    where = null;
  }

  /** A link here may ask for a tab, also while this page is already open. */
  function showWanted() {
    const handed = view.take();
    if (handed) return show(handed.tab, handed.panel);
    const wanted = page.url.searchParams.get("tab");
    // Forms are not kept when you leave the page; the tab is.
    show(TABS.find((item) => item.id === wanted)?.id ?? view.tab);
  }
  afterNavigate(({ from, to }) => {
    // Arriving is handled below; this is a link used while the page is open.
    if (from && from.url.pathname === to?.url.pathname) showWanted();
  });

  onMount(() => {
    showWanted();
    void (async () => {
      try {
        await profileStore.load();
        void latencyStore.fetchLatenciesOnLoad();
      } catch (error) {
        appToast.error(error, { title: "Couldn't load your rules" });
        return;
      }
      try {
        if (await corePruneExpiredTempRules()) await profileStore.refresh();
      } catch {
        // Not running yet: they are removed when it starts.
      }
    })();
    const timer = setInterval(() => (now = Date.now()), 10_000);
    return () => clearInterval(timer);
  });

  // What was opened may belong to another profile now.
  const profileId = $derived(profileStore.profile?.id);
  let shownProfile: string | undefined;
  $effect(() => {
    if (shownProfile && profileId && shownProfile !== profileId) view.open(view.tab);
    shownProfile = profileId;
  });

  const ruleOf = (id: number | string) => view.rules.find((rule) => rule.id === id);
  const tempOf = (id: number | string) => view.temp.find((rule) => rule.id === id);
  const setOf = (id: number | string) => view.sets.find((set) => set.id === id);
  const isLast = (id: number | string) => view.tab === "rules" && view.last?.id === id;

  const panel = $derived.by((): Panel | null => {
    const open = view.panel;
    if (open?.kind === "new") return open;
    if (open && (isLast(open.id) || view.items.some((item) => item.id === open.id))) return open;
    const first = view.tab === "rules" ? undefined : view.items[0];
    return first ? { kind: "open", id: first.id } : null;
  });
  const selected = $derived(panel && panel.kind !== "new" ? panel.id : null);

  const counts = $derived(countWhere(view.rules));
  const CHIPS: { id: Where; label: string; color: string }[] = [
    { id: "server", label: "Through server", color: "bg-chart-1" },
    { id: "direct", label: "Direct", color: "bg-chart-2" },
    { id: "block", label: "Blocked", color: "bg-destructive" },
  ];

  const mode = $derived(profileStore.outboundMode);
  async function useRules() {
    try {
      await coreSetMode("rule");
      await profileStore.refresh();
    } catch (error) {
      appToast.error(error, { title: "Couldn't change it" });
    }
  }

  function handleKey(event: KeyboardEvent) {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (view.picking) view.stopPicking();
  }
</script>

<svelte:window onkeydown={handleKey} />

{#snippet chip(on: boolean, label: string, count: number, color: string | null, onclick: () => void)}
  <button
    type="button"
    aria-pressed={on}
    {onclick}
    class="focus-visible:ring-ring flex h-8 items-center gap-2 rounded-full px-3 text-xs whitespace-nowrap outline-none transition-colors focus-visible:ring-2 {on
      ? ''
      : 'text-muted-foreground hover:text-foreground'}"
    data-item
    data-active={on || undefined}
  >
    {#if color}<span aria-hidden="true" class="size-2 rounded-full {color}"></span>{/if}
    {label}
    <span class="tabular-nums {on ? 'text-muted-foreground' : 'opacity-70'}">{count}</span>
  </button>
{/snippet}

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <HomeCard label="Rules" class="h-full min-h-0 flex-1 overflow-hidden">
    <div class="flex shrink-0 flex-col gap-3.5 px-6 pt-5 pb-3" data-tauri-drag-region>
      <div class="flex items-center justify-between gap-4" data-tauri-drag-region>
        <h1 class="text-xl font-semibold tracking-tight">Rules</h1>
        <Tabs.Root value={view.tab} onValueChange={(value) => show(value as Tab)}>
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
      {#if view.tab === "rules" && view.rules.length > 0}
        <div class="-mx-1.5 -mb-1 flex flex-wrap" use:slidingChips role="group" aria-label="Show rules">
          {@render chip(where === null, "All", view.rules.length, null, () => (where = null))}
          {#each CHIPS as item (item.id)}
            {#if counts[item.id] > 0 || where === item.id}
              {@render chip(where === item.id, item.label, counts[item.id], item.color, () => (where = where === item.id ? null : item.id))}
            {/if}
          {/each}
        </div>
      {/if}
    </div>

    {#if profileStore.profile && mode !== "rule"}
      <div class="bg-background border-border mx-6 mb-3 flex shrink-0 items-center gap-3 rounded-[20px] border py-2.5 ps-4 pe-2.5">
        <p class="min-w-0 flex-1 text-[13px] leading-5">
          Rules are not used now: {mode === "global" ? "everything goes through the server." : "nothing goes through the server."}
        </p>
        <Button size="sm" variant="secondary" onclick={() => void useRules()}>Use rules</Button>
      </div>
    {/if}

    <div data-scroll use:enter={{ key: view.tab, at: TABS.indexOf(tab) }} class="min-h-0 flex-1 thin-scroll ps-3 pe-1 pb-3">
      {#if profileStore.profile}
        <RowMenu>
          {#if view.tab === "rules"}
            <RulesTab {query} {where} {selected} onclear={clear} />
          {:else if view.tab === "temp"}
            <TempTab {query} {now} {selected} onclear={clear} />
          {:else}
            <SetsTab {query} {now} {selected} onclear={clear} />
          {/if}
        </RowMenu>
      {/if}
    </div>

    {#if view.tab === "rules" && view.last}
      {@const last = view.last}
      {@const answers = view.answer === last.id}
      <div class="border-border shrink-0 border-t py-2 ps-3 pe-3.5">
        <button
          type="button"
          aria-current={selected === last.id ? "true" : undefined}
          onclick={() => {
            view.stopPicking();
            view.panel = { kind: "open", id: last.id };
          }}
          class="focus-visible:ring-ring flex h-11 w-full items-center gap-3 rounded-2xl ps-10 pe-3 text-start transition-colors outline-none focus-visible:ring-2 focus-visible:ring-inset {selected ===
          last.id
            ? 'bg-muted'
            : answers
              ? 'bg-primary-tint ring-primary/50 ring-1 ring-inset'
              : 'hover:bg-muted/50'}"
        >
          <RuleIcon rule={last} />
          <span class="flex min-w-0 flex-1 items-baseline gap-2">
            <span class="truncate text-[13px] font-medium">Everything else</span>
            <span class="text-muted-foreground min-w-0 shrink-[4] truncate text-xs">no rule above matched</span>
          </span>
          <span class="flex max-w-[45%] shrink-0 items-center gap-2 text-[13px]">
            <Place to={last.outbound} orphaned={last.orphaned} />
          </span>
        </button>
      </div>
    {:else if view.items.length > 0}
      <p class="text-muted-foreground border-border flex shrink-0 items-center gap-3 border-t px-6 py-4 text-xs">
        <HugeiconsIcon icon={InformationCircleIcon} class="size-4.5 shrink-0" />
        {view.tab === "temp"
          ? "Temporary rules come before the others and remove themselves when their time is up."
          : "A rule set is a ready list of websites, used as one rule. They are checked before your “Always on” rules."}
      </p>
    {/if}
    <RestartBar />
  </HomeCard>

  <SideColumn open={!!(view.picking || panel || view.tab === "rules")}>
      {#if view.picking && view.chosen.length > 0}
        <SeveralPanel live={picks.live} />
      {:else if !panel}
        <WherePanel live={picks.live} {now} />
      {:else if view.tab === "rulesets"}
        {#if panel.kind === "new"}
          <SetForm live={picks.live} />
        {:else}
          {@const set = setOf(panel.id)}
          {#if set}
            {#key `${panel.kind} ${set.id}`}
              {#if panel.kind === "edit"}
                <SetForm {set} live={picks.live} />
              {:else}
                <SetPanel {set} live={picks.live} {now} />
              {/if}
            {/key}
          {/if}
        {/if}
      {:else}
        {@const temporary = view.tab === "temp"}
        {#if panel.kind === "new"}
          {#key view.tab}
            <RuleForm start={panel.match} through={panel.outbound} {temporary} live={picks.live} />
          {/key}
        {:else}
          {@const temp = temporary ? tempOf(panel.id) : undefined}
          {@const rule = temp ?? (isLast(panel.id) ? view.last : ruleOf(panel.id))}
          {#if rule}
            {#key `${panel.kind} ${rule.id}`}
              {#if panel.kind === "edit" && rule.kind !== "FINAL"}
                <RuleForm {rule} {temporary} live={picks.live} />
              {:else}
                <RulePanel {rule} {temp} live={picks.live} {now} />
              {/if}
            {/key}
          {/if}
        {/if}
      {/if}
  </SideColumn>
</div>
