<script lang="ts">
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { slide } from "svelte/transition";
  import { prefersReducedMotion } from "svelte/motion";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowDown01Icon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import * as Select from "$lib/components/ui/select";
  import {
    coreCreatePolicy,
    coreProxyCreate,
    coreUpdatePolicy,
    coreUpdateProxy,
  } from "$lib/core/api";
  import {
    DEFAULT_TOLERANCE_MS,
    draftOf,
    GROUP_WAYS,
    policyFields,
    rulesUsing,
    usesTolerance,
    wayInfo,
    type GroupDraft,
    type GroupWay,
  } from "$lib/core/groups";
  import { countOf } from "$lib/core/server-view";
  import type { Proxy, ProxyPolicy, ProxyServerConfig } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { FIELD, WAY_ICONS, WELL } from "./look";
  import Mark from "./mark.svelte";
  import OrderList from "./order-list.svelte";
  import Panel from "./panel.svelte";
  import PickList from "./pick-list.svelte";
  import ShareList from "./share-list.svelte";
  import { serversView as view } from "./view.svelte";

  let { policy = null, chain = null }: { policy?: ProxyPolicy | null; chain?: Proxy | null } =
    $props();

  function firstDraft(): GroupDraft {
    if (policy) return draftOf(policy);
    if (chain) {
      const members = [...(chain.config?.proxies ?? [])];
      return { name: chain.title, way: "row", members, weights: {}, toleranceMs: null };
    }
    return { name: "", way: "fastest", members: [], weights: {}, toleranceMs: null };
  }
  // The page makes a new form for every group, so these are read once.
  // svelte-ignore state_referenced_locally
  const isNew = !policy && !chain;
  let draft = $state(firstDraft());
  let step = $state<"way" | "servers">(isNew ? "way" : "servers");
  let advancedOpen = $state(false);

  const tag = $derived(policy?.tag ?? chain?.tag ?? "");
  const ordered = $derived(draft.way === "row" || draft.way === "failover");
  const minimum = $derived(draft.way === "row" ? 2 : 1);
  // A row can't go through another row, and a saved group keeps its type.
  const ways = GROUP_WAYS.filter((way) => isNew || (chain ? way.id === "row" : way.id !== "row"));

  const available = $derived.by(() => {
    const usable = profileStore.proxies
      .filter((p) => p.enabled && p.tag !== tag && (draft.way !== "row" || p.protocol !== "chain"))
      .map((p) => p.tag);
    // Members that are turned off or are groups still show, so they can be removed.
    const extra = draft.members.filter((member) => !usable.includes(member));
    return [...extra, ...usable];
  });
  const chosen = $derived(new Set(draft.members));

  function setWay(way: GroupWay) {
    draft.way = way;
    if (way === "row") {
      const chains = new Set(
        profileStore.proxies.filter((p) => p.protocol === "chain").map((p) => p.tag),
      );
      draft.members = draft.members.filter((member) => !chains.has(member));
    }
  }

  function toggle(member: string) {
    draft.members = chosen.has(member)
      ? draft.members.filter((item) => item !== member)
      : [...draft.members, member];
  }

  const TOLERANCES = [20, 50, 100, 200, 500];
  const tolerance = $derived(draft.toleranceMs || DEFAULT_TOLERANCE_MS);
  const tolerances = $derived([...new Set([...TOLERANCES, tolerance])].sort((a, b) => a - b));

  const problem = $derived(
    !draft.name.trim()
      ? "Give it a name"
      : draft.members.length < minimum
        ? minimum === 1
          ? "Pick at least one server"
          : "Pick at least two servers"
        : null,
  );

  async function save() {
    if (problem) return;
    let savedTag = tag;
    const saved = await view.run("Couldn't save the group", async () => {
      if (draft.way === "row") {
        const config: ProxyServerConfig = {
          tag,
          name: draft.name.trim(),
          address: "",
          port: 0,
          type: "chain",
          proxies: $state.snapshot(draft.members),
        };
        if (chain) await coreUpdateProxy({ tag, title: config.name, config });
        else savedTag = (await coreProxyCreate({ title: config.name, config })).tag;
      } else {
        const fields = policyFields($state.snapshot(draft));
        if (policy) await coreUpdatePolicy({ tag, ...fields });
        else {
          const created = await coreCreatePolicy({
            ...fields,
            selected_member_tag: fields.kind === "selector" ? fields.members[0] : null,
          });
          savedTag = created.tag;
        }
      }
      await profileStore.refresh();
    });
    if (saved) view.panel = { kind: "group", tag: savedTag };
  }

  const motion = $derived({ duration: prefersReducedMotion.current ? 0 : 180 });

  const rules = $derived(isNew ? 0 : rulesUsing(profileStore.profile, tag));
</script>

{#snippet wayRow(way: (typeof GROUP_WAYS)[number])}
  {@const on = draft.way === way.id}
  <button
    type="button"
    role="radio"
    aria-checked={on}
    onclick={() => setWay(way.id)}
    class="focus-visible:ring-ring flex w-full items-center gap-3 rounded-2xl px-3 py-2 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
  >
    <HugeiconsIcon icon={WAY_ICONS[way.id]} class="text-muted-foreground size-4.5 shrink-0" />
    <span class="min-w-0 flex-1">
      <span class="block text-[13px]">{way.label}</span>
      <span class="text-muted-foreground block text-xs">{way.hint}</span>
    </span>
    <Mark {on} />
  </button>
{/snippet}

{#snippet nameField()}
  <label class="block">
    <span class="mb-2.5 block text-[13px] font-medium">Name</span>
    <!-- svelte-ignore a11y_autofocus -->
    <Input bind:value={draft.name} class={FIELD} maxlength={100} placeholder="Streaming" autofocus={isNew} />
  </label>
{/snippet}

<Panel
  title={isNew ? "New group" : `Edit ${draft.name || "group"}`}
  subtitle={isNew
    ? step === "way"
      ? "How should it choose a server?"
      : wayInfo(draft.way).label
    : rules
      ? `Used by ${countOf(rules, "rule")}`
      : "No rule uses it"}
  onback={isNew && step === "servers" ? () => (step = "way") : undefined}
  onclose={() => (view.panel = isNew ? null : { kind: "group", tag })}
>
  {#if step === "way"}
    {@render nameField()}
    <div role="radiogroup" aria-label="How it chooses" class="flex flex-col gap-4">
      <div use:slidingChoices class={WELL}>
        {#each ways.filter((way) => !way.advanced) as way (way.id)}{@render wayRow(way)}{/each}
      </div>
      <button
        type="button"
        aria-expanded={advancedOpen}
        onclick={() => (advancedOpen = !advancedOpen)}
        class="focus-visible:ring-ring flex items-center justify-between rounded-lg text-[13px] font-medium outline-none focus-visible:ring-2"
      >
        Advanced
        <HugeiconsIcon
          icon={ArrowDown01Icon}
          class="text-muted-foreground size-4 transition-transform {advancedOpen ? 'rotate-180' : ''}"
        />
      </button>
      {#if advancedOpen}
        <div use:slidingChoices class={WELL} transition:slide={motion}>
          {#each ways.filter((way) => way.advanced) as way (way.id)}{@render wayRow(way)}{/each}
        </div>
      {/if}
    </div>
  {:else}
    {#if !isNew}
      {@render nameField()}
      {#if !chain}
        <div>
          <span class="mb-2.5 block text-[13px] font-medium">How it chooses</span>
          <Select.Root type="single" value={draft.way} onValueChange={(v) => v && setWay(v as GroupWay)}>
            <Select.Trigger class={FIELD} aria-label="How it chooses">{wayInfo(draft.way).label}</Select.Trigger>
            <Select.Content>
              {#each ways as way (way.id)}
                <Select.Item value={way.id} label={way.label}>{way.label}</Select.Item>
              {/each}
            </Select.Content>
          </Select.Root>
          <p class="text-muted-foreground mt-2 px-1 text-xs">{wayInfo(draft.way).hint}</p>
        </div>
      {/if}
    {/if}

    {#if ordered && draft.members.length > 0}
      <div>
        <h3 class="mb-2.5 text-[13px] font-medium">{draft.way === "row" ? "The path" : "Order"}</h3>
        <OrderList
          tags={draft.members}
          path={draft.way === "row"}
          onchange={(tags) => (draft.members = tags)}
        />
      </div>
    {:else if draft.way === "share" && draft.members.length > 0}
      <div>
        <h3 class="mb-2.5 text-[13px] font-medium">Share for each server</h3>
        <ShareList
          tags={draft.members}
          weights={draft.weights}
          onchange={(member, weight) => (draft.weights[member] = weight)}
        />
      </div>
    {/if}

    {#if usesTolerance(draft.way)}
      <div>
        <span class="mb-2.5 block text-[13px] font-medium">
          {draft.way === "fastest"
            ? "Change server only when another is faster by"
            : "Leave out servers slower than the best by"}
        </span>
        <Select.Root
          type="single"
          value={String(tolerance)}
          onValueChange={(v) => v && (draft.toleranceMs = Number(v))}
        >
          <Select.Trigger class={FIELD} aria-label="Difference in ms">{tolerance} ms</Select.Trigger>
          <Select.Content>
            {#each tolerances as ms (ms)}
              <Select.Item value={String(ms)} label="{ms} ms">{ms} ms</Select.Item>
            {/each}
          </Select.Content>
        </Select.Root>
        <p class="text-muted-foreground mt-2 px-1 text-xs">
          {draft.way === "fastest"
            ? "A higher number means fewer changes."
            : "They come back when they get faster."}
        </p>
      </div>
    {/if}

    <div>
      <div class="mb-1.5 flex h-6 items-center justify-between gap-2">
        <h3 class="text-[13px] font-medium">
          Servers
          <span class="text-muted-foreground ms-1 font-normal tabular-nums">{draft.members.length} chosen</span>
        </h3>
        {#if draft.way !== "row"}
          <Button
            variant="ghost"
            size="xs"
            onclick={() =>
              (draft.members = draft.members.length
                ? []
                : available)}
          >
            {draft.members.length ? "Clear" : "Choose all"}
          </Button>
        {/if}
      </div>
      <PickList
        tags={available}
        several
        label="Servers"
        chosen={(item) => chosen.has(item)}
        onpick={toggle}
      />
    </div>
  {/if}

  {#snippet footer()}
    {#if step === "way"}
      <Button size="lg" disabled={!draft.name.trim()} onclick={() => (step = "servers")}>
        Choose servers
      </Button>
    {:else}
      <Button size="lg" disabled={!!problem || view.busy} onclick={() => void save()}>
        {problem ?? (isNew ? "Create group" : "Save")}
      </Button>
    {/if}
  {/snippet}
</Panel>
