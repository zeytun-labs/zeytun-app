<script lang="ts">
  // Delete a subscription. Keeping its nodes as manual is one click; deleting
  // them shows everything that used them, grouped by place. One strategy
  // decides for all of it; any group or single item can be overridden. Every
  // change re-runs the backend's dry run, so the list (including follow-on
  // items such as rules that pointed at a group that ends up deleted) is
  // exactly what Delete will do.
  import * as Dialog from "$lib/components/ui/dialog";
  import * as RadioGroup from "$lib/components/ui/radio-group/index.js";
  import * as Select from "$lib/components/ui/select";
  import { Button } from "$lib/components/ui/button";
  import { Label } from "$lib/components/ui/label/index.js";
  import Spinner from "$lib/components/ui/spinner/spinner.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { toast } from "svelte-sonner";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowTurnDownIcon, AlertCircleIcon } from "@hugeicons/core-free-icons";
  import type {
    DeletePlanItem,
    DeleteSubscriptionInput,
    ResolutionAction,
    ResolutionActionKind,
    ResolutionOverride,
    ResolutionStrategy,
    SubscriptionDeleteMode,
    SubscriptionDeletePlan,
    SubscriptionDeletePreview,
    SubscriptionDependencyKind,
    SubscriptionSource,
  } from "$lib/core/types";

  interface Props {
    open: boolean;
    source: SubscriptionSource | null;
  }

  let { open = $bindable(), source }: Props = $props();

  const DEFAULT_TARGET = "root-policy";

  let preview = $state<SubscriptionDeletePreview | null>(null);
  let plan = $state<SubscriptionDeletePlan | null>(null);
  let loading = $state(false);
  let planning = $state(false);
  let deleting = $state(false);
  let mode = $state<SubscriptionDeleteMode>("keep_as_manual");
  let strategy = $state<"recommended" | "replace_with" | "remove_all">("recommended");
  let strategyTarget = $state(DEFAULT_TARGET);
  let overrides = $state<Record<string, ResolutionAction>>({});

  const key = (kind: SubscriptionDependencyKind, owner: string) => `${kind}\u0000${owner}`;

  // Load a fresh preview each time the dialog opens.
  $effect(() => {
    if (open && source) void load(source);
  });

  async function load(target: SubscriptionSource) {
    loading = true;
    preview = null;
    plan = null;
    overrides = {};
    strategy = "recommended";
    strategyTarget = DEFAULT_TARGET;
    try {
      preview = await subscriptionsStore.deletePreview(target.id);
      plan = preview.plan;
      mode = preview.dependencies.length === 0 ? "delete_nodes" : "keep_as_manual";
    } catch (e: any) {
      toast.error(`Couldn't check what uses this subscription: ${e?.message ?? e}`);
      open = false;
    } finally {
      loading = false;
    }
  }

  function resolutionStrategy(): ResolutionStrategy {
    if (strategy === "replace_with") return { type: "replace_with", target: strategyTarget };
    return { type: strategy };
  }

  function input(): DeleteSubscriptionInput | null {
    if (!preview) return null;
    const list: ResolutionOverride[] = Object.entries(overrides).map(([k, action]) => {
      const [kind, owner] = k.split("\u0000");
      return { kind: kind as SubscriptionDependencyKind, owner, action };
    });
    return {
      profile_id: preview.profile_id,
      source_id: preview.source_id,
      preview_token: preview.preview_token,
      confirmed: true,
      mode,
      resolutions: { strategy: resolutionStrategy(), overrides: list },
    };
  }

  // Re-plan whenever a choice changes. A newer request wins over an older one.
  let planRequest = 0;
  async function replan() {
    const request = input();
    if (!request || mode !== "delete_nodes") return;
    const id = ++planRequest;
    planning = true;
    try {
      const next = await subscriptionsStore.deletePlan(request);
      if (id === planRequest) plan = next;
    } catch (e: any) {
      if (id === planRequest) toast.error(`${e?.message ?? e}`);
    } finally {
      if (id === planRequest) planning = false;
    }
  }

  function setStrategy(next: typeof strategy) {
    strategy = next;
    overrides = {};
    void replan();
  }

  function setOverride(item: DeletePlanItem, action: ResolutionAction) {
    overrides = { ...overrides, [key(item.kind, item.owner)]: action };
    void replan();
  }

  // Mirrors the backend's `from_strategy` so a group-level choice maps onto
  // each item the same way the global one does.
  function actionFor(item: DeletePlanItem, choice: string): ResolutionAction {
    const has = (k: ResolutionActionKind) => item.options.includes(k);
    if (choice.startsWith("replace:") && has("replace")) {
      return { type: "replace", target: choice.slice("replace:".length) };
    }
    if (choice === "remove_all") {
      if (has("delete")) return { type: "delete" };
      if (has("remove")) return { type: "remove" };
    }
    return item.action;
  }

  function setGroup(items: DeletePlanItem[], choice: string) {
    const next = { ...overrides };
    for (const item of items) next[key(item.kind, item.owner)] = actionFor(item, choice);
    overrides = next;
    void replan();
  }

  const encode = (a: ResolutionAction) => (a.type === "replace" ? `replace:${a.target}` : a.type);
  const decode = (v: string): ResolutionAction =>
    v.startsWith("replace:")
      ? { type: "replace", target: v.slice("replace:".length) }
      : ({ type: v } as ResolutionAction);

  function targetLabel(tag: string) {
    return plan?.replace_targets.find((t) => t.tag === tag)?.label ?? tag;
  }

  const ACTION_LABELS: Partial<Record<SubscriptionDependencyKind, Partial<Record<ResolutionActionKind, string>>>> = {
    policy_member: { remove: "Remove from group" },
    empty_policy: { delete: "Delete group" },
    proxy_chain: { delete: "Delete proxy" },
    proxy_detour: { remove: "Connect without detour", delete: "Delete proxy" },
    route: { delete: "Delete rule", disable: "Turn off rule" },
    temp_rule: { delete: "Delete rule", disable: "Turn off rule" },
    session_rule: { delete: "Delete rule", disable: "Turn off rule" },
    dns_detour: { remove: "Use follow mode" },
    ruleset_action: { disable: "Turn off rule set" },
    ruleset_download_policy: { remove: "Default download" },
  };

  function choicesFor(item: DeletePlanItem): { value: string; label: string }[] {
    const choices: { value: string; label: string }[] = [];
    for (const option of item.options) {
      if (option === "replace") {
        for (const t of plan?.replace_targets ?? []) {
          if (t.tag !== item.owner) choices.push({ value: `replace:${t.tag}`, label: `Use ${t.label}` });
        }
      } else {
        choices.push({ value: option, label: ACTION_LABELS[item.kind]?.[option] ?? option });
      }
    }
    return choices;
  }

  function actionLabel(item: DeletePlanItem) {
    const a = item.action;
    if (a.type === "replace") return `Use ${targetLabel(a.target)}`;
    return ACTION_LABELS[item.kind]?.[a.type] ?? a.type;
  }

  const PLACES: { title: string; kinds: SubscriptionDependencyKind[] }[] = [
    { title: "Groups", kinds: ["policy_member", "empty_policy"] },
    { title: "Proxies", kinds: ["proxy_chain", "proxy_detour"] },
    { title: "Rules", kinds: ["final", "route", "temp_rule", "session_rule"] },
    { title: "DNS", kinds: ["dns_detour"] },
    { title: "Rule sets", kinds: ["ruleset_action", "ruleset_download_policy"] },
  ];

  const KIND_LABELS: Record<SubscriptionDependencyKind, string> = {
    empty_policy: "Group",
    policy_member: "Group",
    policy_selection: "Group",
    proxy_chain: "Chain",
    proxy_detour: "Detour",
    route: "Rule",
    final: "Final",
    temp_rule: "Temporary rule",
    session_rule: "Session rule",
    dns_detour: "DNS server",
    ruleset_action: "Rule set",
    ruleset_download_policy: "Rule set download",
  };

  let places = $derived(
    PLACES.map((p) => ({
      ...p,
      items: (plan?.items ?? []).filter((i) => p.kinds.includes(i.kind)),
    })).filter((p) => p.items.length > 0),
  );

  let changeCount = $derived(plan?.items.length ?? 0);

  let summary = $derived.by(() => {
    if (!plan) return "";
    const s = plan.summary;
    return [
      s.replaced && `${s.replaced} pointed elsewhere`,
      s.removed && `${s.removed} cleared`,
      s.deleted && `${s.deleted} deleted`,
      s.disabled && `${s.disabled} turned off`,
    ]
      .filter(Boolean)
      .join(" · ");
  });

  async function confirm() {
    const request = input();
    if (!request || !source) return;
    deleting = true;
    const name = source.settings.name;
    try {
      const undoToken = await subscriptionsStore.delete(request);
      open = false;
      toast.success(`Deleted "${name}"`, {
        duration: 10_000,
        action: {
          label: "Undo",
          onClick: async () => {
            try {
              await subscriptionsStore.undoDelete(undoToken, request.profile_id);
              toast.success(`Restored "${name}"`);
            } catch (e: any) {
              toast.error(`Couldn't undo: ${e?.message ?? e}`);
            }
          },
        },
      });
    } catch (e: any) {
      toast.error(`Couldn't delete: ${e?.message ?? e}`);
    } finally {
      deleting = false;
    }
  }

  const STRATEGIES = [
    { value: "recommended", title: "Decide per item", hint: "Starts with the recommended choice for each" },
    { value: "replace_with", title: "Replace everywhere", hint: "Point everything at one outbound" },
    { value: "remove_all", title: "Remove everything", hint: "Delete rules and proxies that used these nodes; Final and rule sets use the selected proxy" },
  ] as const;
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-2xl">
    <Dialog.Header>
      <Dialog.Title>Delete "{source?.settings.name}"</Dialog.Title>
      <Dialog.Description>
        {#if loading}
          Checking what uses this subscription…
        {:else if preview}
          {preview.proxy_tags.length} node(s) from this subscription
          {#if preview.dependencies.length > 0}
            are used in {plan?.items.length ?? 0} place(s).
          {:else}
            aren't used anywhere else.
          {/if}
        {/if}
      </Dialog.Description>
    </Dialog.Header>

    {#if !loading && preview}
      <RadioGroup.Root
        bind:value={mode}
        onValueChange={() => void replan()}
        class="grid grid-cols-2 gap-2"
      >
        <Label
          for="del-keep"
          class="flex cursor-pointer items-start gap-2 rounded-lg border p-3 has-[[data-state=checked]]:border-primary"
        >
          <RadioGroup.Item value="keep_as_manual" id="del-keep" class="mt-0.5" />
          <span class="flex flex-col gap-0.5">
            <span class="text-xs font-medium">Keep nodes</span>
            <span class="text-[11px] font-normal text-muted-foreground">
              They become manual nodes; nothing else changes.
            </span>
          </span>
        </Label>
        <Label
          for="del-nodes"
          class="flex cursor-pointer items-start gap-2 rounded-lg border p-3 has-[[data-state=checked]]:border-primary"
        >
          <RadioGroup.Item value="delete_nodes" id="del-nodes" class="mt-0.5" />
          <span class="flex flex-col gap-0.5">
            <span class="text-xs font-medium">Delete nodes</span>
            <span class="text-[11px] font-normal text-muted-foreground">
              Choose what happens to everything that used them.
            </span>
          </span>
        </Label>
      </RadioGroup.Root>

      {#if mode === "delete_nodes" && plan && plan.items.length > 0}
        <div class="grid grid-cols-3 gap-2">
          {#each STRATEGIES as s (s.value)}
            <button
              type="button"
              class="flex flex-col gap-1 rounded-lg border p-2.5 text-left transition-colors hover:bg-muted/50 {strategy ===
              s.value
                ? 'border-primary ring-1 ring-primary'
                : ''}"
              onclick={() => setStrategy(s.value)}
            >
              <span class="text-xs font-medium">{s.title}</span>
              <span class="text-[11px] text-muted-foreground">{s.hint}</span>
              {#if s.value === "replace_with" && strategy === "replace_with"}
                <Select.Root
                  type="single"
                  value={strategyTarget}
                  onValueChange={(v) => {
                    if (v) {
                      strategyTarget = v;
                      overrides = {};
                      void replan();
                    }
                  }}
                >
                  <Select.Trigger size="sm" class="mt-1 w-full text-xs" onclick={(e) => e.stopPropagation()}>
                    {targetLabel(strategyTarget)}
                  </Select.Trigger>
                  <Select.Content>
                    {#each plan.replace_targets as t (t.tag)}
                      <Select.Item value={t.tag} label={t.label}>{t.label}</Select.Item>
                    {/each}
                  </Select.Content>
                </Select.Root>
              {/if}
            </button>
          {/each}
        </div>

        <div class="max-h-[42vh] overflow-y-auto rounded-lg border">
          {#each places as place (place.title)}
            <div class="border-b last:border-b-0">
              <div class="flex items-center justify-between gap-2 bg-muted/40 px-3 py-1.5">
                <span class="text-xs font-medium">
                  {place.title}
                  <span class="font-normal text-muted-foreground">{place.items.length}</span>
                  {#if place.items.some((i) => i.overridden)}
                    <span class="ml-1 rounded bg-primary/10 px-1.5 py-0.5 text-[10px] text-primary">custom</span>
                  {/if}
                </span>
                {#if place.items.length > 1}
                  <Select.Root type="single" value="" onValueChange={(v) => v && setGroup(place.items, v)}>
                    <Select.Trigger size="sm" class="h-7 w-44 text-[11px]">Set all…</Select.Trigger>
                    <Select.Content>
                      <Select.Item value="remove_all" label="Remove or delete all">Remove or delete all</Select.Item>
                      {#each plan.replace_targets as t (t.tag)}
                        <Select.Item value={`replace:${t.tag}`} label={`Use ${t.label}`}>Use {t.label}</Select.Item>
                      {/each}
                    </Select.Content>
                  </Select.Root>
                {/if}
              </div>
              {#each place.items as item (key(item.kind, item.owner))}
                <div class="px-3 py-1.5 {item.caused_by ? 'pl-7' : ''}">
                  <div class="flex items-center justify-between gap-3">
                    <div class="min-w-0 text-xs">
                      {#if item.caused_by}
                        <HugeiconsIcon icon={ArrowTurnDownIcon} class="mr-1 inline size-3 -scale-x-100 text-muted-foreground" />
                      {/if}
                      <span class="text-muted-foreground">{KIND_LABELS[item.kind]}</span>
                      <span class="font-medium">{item.owner_label}</span>
                      {#if item.targets.length > 0}
                        <span class="text-muted-foreground">· uses {item.targets.join(", ")}</span>
                      {/if}
                    </div>
                    <Select.Root
                      type="single"
                      value={encode(item.action)}
                      onValueChange={(v) => v && setOverride(item, decode(v))}
                    >
                      <Select.Trigger
                        size="sm"
                        class="h-7 w-44 shrink-0 text-[11px] {item.overridden ? 'border-primary/50' : ''}"
                      >
                        {actionLabel(item)}
                      </Select.Trigger>
                      <Select.Content>
                        {#each choicesFor(item) as c (c.value)}
                          <Select.Item value={c.value} label={c.label}>{c.label}</Select.Item>
                        {/each}
                      </Select.Content>
                    </Select.Root>
                  </div>
                  {#if item.caused_by}
                    <p class="text-[11px] text-muted-foreground">
                      {item.kind === "empty_policy" ? "No members left" : `Because ${item.caused_by} is deleted`}
                    </p>
                  {/if}
                </div>
              {/each}
            </div>
          {/each}
        </div>
      {/if}

      {#if mode === "delete_nodes" && plan?.error}
        <p class="flex items-center gap-1.5 text-xs text-destructive">
          <HugeiconsIcon icon={AlertCircleIcon} class="size-3.5" />
          {plan.error}
        </p>
      {/if}
    {/if}

    <Dialog.Footer class="items-center gap-2 sm:justify-between">
      <span class="text-[11px] text-muted-foreground">
        {#if mode === "delete_nodes" && summary}
          {#if planning}<Spinner class="mr-1 inline size-3" />{/if}{summary}
        {/if}
      </span>
      <div class="flex gap-2">
        <Button variant="outline" disabled={deleting} onclick={() => (open = false)}>Cancel</Button>
        <Button
          variant="destructive"
          disabled={loading || deleting || planning || (mode === "delete_nodes" && !!plan?.error)}
          onclick={confirm}
        >
          {#if deleting}<Spinner class="mr-2 size-4" />{/if}
          {#if mode === "delete_nodes" && changeCount > 0}
            Delete and apply {changeCount} change{changeCount === 1 ? "" : "s"}
          {:else}
            Delete subscription
          {/if}
        </Button>
      </div>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
