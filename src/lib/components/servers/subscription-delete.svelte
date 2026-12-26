<script lang="ts">
  // Delete a subscription. Shows everything that used its servers, grouped by
  // place. One choice decides for all of it; "one by one" opens the list, where
  // any place or single item can be changed. Keeping the servers is one switch. Every
  // change re-runs the backend's dry run, so the list (including follow-on
  // items such as rules that pointed at a group that ends up deleted) is
  // exactly what Delete will do.
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { untrack } from "svelte";
  import * as Select from "$lib/components/ui/select";
  import { Button } from "$lib/components/ui/button";
  import Spinner from "$lib/components/ui/spinner/spinner.svelte";
  import { Switch } from "$lib/components/ui/switch";
  import { countOf } from "$lib/core/server-view";
  import { appToast } from "$lib/toast";
  import { offerUndo } from "$lib/undo";
  import Mark from "./mark.svelte";
  import Panel from "./panel.svelte";
  import { WELL } from "./look";
  import { serversView as view } from "./view.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowTurnDownIcon, Delete02Icon } from "@hugeicons/core-free-icons";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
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

  let { source }: { source: SubscriptionSource } = $props();

  let preview = $state<SubscriptionDeletePreview | null>(null);
  let plan = $state<SubscriptionDeletePlan | null>(null);
  let loading = $state(false);
  let planning = $state(false);
  let deleting = $state(false);
  let mode = $state<SubscriptionDeleteMode>("delete_nodes");
  // "main" and "each" both start from the backend's recommended choices, which
  // point rules at the main group; "each" also shows them.
  let choice = $state<"main" | "remove_all" | "each">("main");
  let overrides = $state<Record<string, ResolutionAction>>({});

  const key = (kind: SubscriptionDependencyKind, owner: string) => `${kind}\u0000${owner}`;

  $effect(() => {
    const id = source.id;
    untrack(() => void load(id));
  });

  async function load(id: string) {
    loading = true;
    try {
      preview = await subscriptionsStore.deletePreview(id);
      plan = preview.plan;
    } catch (error) {
      appToast.error(error, { title: "Couldn't check what uses this subscription" });
      close();
    } finally {
      loading = false;
    }
  }

  const close = () => (view.panel = { kind: "subscription", id: source.id });

  function resolutionStrategy(): ResolutionStrategy {
    return { type: choice === "remove_all" ? "remove_all" : "recommended" };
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
      if (id === planRequest) appToast.error(e, { title: "Couldn't check that" });
    } finally {
      if (id === planRequest) planning = false;
    }
  }

  function setChoice(next: typeof choice) {
    choice = next;
    overrides = {};
    void replan();
  }

  function setOverride(item: DeletePlanItem, action: ResolutionAction) {
    overrides = { ...overrides, [key(item.kind, item.owner)]: action };
    void replan();
  }

  // Mirrors the backend's `from_strategy` so a group-level choice maps onto
  // each item the same way the global one does.
  function actionFor(item: DeletePlanItem, wanted: string): ResolutionAction {
    const has = (k: ResolutionActionKind) => item.options.includes(k);
    if (wanted.startsWith("replace:") && has("replace")) {
      return { type: "replace", target: wanted.slice("replace:".length) };
    }
    if (wanted === "remove_all") {
      if (has("delete")) return { type: "delete" };
      if (has("remove")) return { type: "remove" };
    }
    return item.action;
  }

  function setPlace(items: DeletePlanItem[], wanted: string) {
    const next = { ...overrides };
    for (const item of items) next[key(item.kind, item.owner)] = actionFor(item, wanted);
    overrides = next;
    void replan();
  }

  const encode = (a: ResolutionAction) => (a.type === "replace" ? `replace:${a.target}` : a.type);
  const decode = (v: string): ResolutionAction =>
    v.startsWith("replace:")
      ? { type: "replace", target: v.slice("replace:".length) }
      : ({ type: v } as ResolutionAction);

  function targetLabel(tag: string) {
    if (tag === DEFAULT_POLICY_TAG) return "Main group";
    return plan?.replace_targets.find((t) => t.tag === tag)?.label ?? tag;
  }

  const ACTION_LABELS: Partial<Record<SubscriptionDependencyKind, Partial<Record<ResolutionActionKind, string>>>> = {
    policy_member: { remove: "Remove from group" },
    empty_policy: { delete: "Delete group" },
    proxy_chain: { delete: "Delete group" },
    proxy_detour: { remove: "Connect directly", delete: "Delete server" },
    route: { delete: "Delete rule", disable: "Turn off rule" },
    temp_rule: { delete: "Delete rule", disable: "Turn off rule" },
    session_rule: { delete: "Delete rule", disable: "Turn off rule" },
    dns_detour: { remove: "Follow the connection" },
    ruleset_action: { disable: "Turn off rule set" },
    ruleset_download_policy: { remove: "Default download" },
  };

  function choicesFor(item: DeletePlanItem): { value: string; label: string }[] {
    const choices: { value: string; label: string }[] = [];
    for (const option of item.options) {
      if (option === "replace") {
        for (const t of plan?.replace_targets ?? []) {
          if (t.tag !== item.owner) choices.push({ value: `replace:${t.tag}`, label: `Use ${targetLabel(t.tag)}` });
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
    { title: "Servers", kinds: ["proxy_chain", "proxy_detour"] },
    { title: "Rules", kinds: ["final", "route", "temp_rule", "session_rule"] },
    { title: "DNS", kinds: ["dns_detour"] },
    { title: "Rule sets", kinds: ["ruleset_action", "ruleset_download_policy"] },
  ];

  const KIND_LABELS: Record<SubscriptionDependencyKind, string> = {
    empty_policy: "Group",
    policy_member: "Group",
    policy_selection: "Group",
    proxy_chain: "Servers in a row",
    proxy_detour: "Server",
    route: "Rule",
    final: "Everything else",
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

  const uses = $derived(preview?.dependencies.length ? (plan?.items.length ?? 0) : 0);

  async function confirm() {
    const request = input();
    if (!request || deleting) return;
    deleting = true;
    const { name } = source.settings;
    try {
      const undoToken = await subscriptionsStore.delete(request);
      view.panel = null;
      offerUndo({
        what: `"${name}"`,
        profileId: request.profile_id,
        undo: () => subscriptionsStore.undoDelete(undoToken, request.profile_id),
      });
    } catch (error) {
      appToast.error(error, { title: "Couldn't delete it" });
    } finally {
      deleting = false;
    }
  }

  const CHOICES = [
    { value: "main", title: "Use Main group instead", hint: "Rules keep working" },
    { value: "remove_all", title: "Delete them too", hint: "Groups, rules and servers that need it" },
    { value: "each", title: "Decide one by one", hint: "" },
  ] as const;
</script>

<Panel
  title="Delete {source.settings.name}?"
  subtitle={loading || !preview
    ? "Checking what uses it"
    : `${countOf(preview.proxy_tags.length, "server")}, ${uses ? `used in ${countOf(uses, "place")}` : "not used anywhere"}`}
  onclose={close}
>
  {#if loading}
    <div class="flex justify-center py-10"><Spinner class="text-primary size-5" /></div>
  {:else if preview}
    {#if mode === "delete_nodes" && uses > 0}
      <div>
        <h3 class="mb-2.5 text-[13px] font-medium">Used by</h3>
        <div class={WELL}>
          {#each places as place (place.title)}
            {#if choice === "each"}
              <div class="flex items-center justify-between gap-3 px-3 pt-2.5 pb-1">
                <span class="text-muted-foreground text-xs">{place.title}</span>
                {#if place.items.length > 1}
                  <Select.Root type="single" value="" onValueChange={(v) => v && setPlace(place.items, v)}>
                    <Select.Trigger size="sm" class="h-7! text-xs">Change all</Select.Trigger>
                    <Select.Content>
                      <Select.Item value="remove_all" label="Remove or delete all">Remove or delete all</Select.Item>
                      {#each plan?.replace_targets ?? [] as t (t.tag)}
                        <Select.Item value={`replace:${t.tag}`} label={`Use ${targetLabel(t.tag)}`}>Use {targetLabel(t.tag)}</Select.Item>
                      {/each}
                    </Select.Content>
                  </Select.Root>
                {/if}
              </div>
            {/if}
            {#each place.items as item (key(item.kind, item.owner))}
              <div class="px-3 py-2 {item.caused_by && choice === 'each' ? 'ps-6' : ''}">
                <div class="flex items-center gap-2 text-[13px]">
                  {#if item.caused_by}
                    <HugeiconsIcon icon={ArrowTurnDownIcon} class="text-muted-foreground size-3.5 shrink-0 -scale-x-100" />
                  {/if}
                  <span class="truncate" title={item.owner_label}>{item.owner_label}</span>
                  <span class="text-muted-foreground shrink-0">{KIND_LABELS[item.kind]}</span>
                </div>
                {#if choice === "each"}
                  {#if item.targets.length > 0 || item.caused_by}
                    <p class="text-muted-foreground truncate text-xs">
                      {item.targets.length > 0
                        ? `Uses ${item.targets.join(", ")}`
                        : item.kind === "empty_policy"
                          ? "No servers left"
                          : `Because ${item.caused_by} is deleted`}
                    </p>
                  {/if}
                  <Select.Root
                    type="single"
                    value={encode(item.action)}
                    onValueChange={(v) => v && setOverride(item, decode(v))}
                  >
                    <Select.Trigger size="sm" class="bg-muted mt-1.5 w-full text-xs {item.overridden ? 'border-primary' : ''}">
                      {actionLabel(item)}
                    </Select.Trigger>
                    <Select.Content>
                      {#each choicesFor(item) as c (c.value)}
                        <Select.Item value={c.value} label={c.label}>{c.label}</Select.Item>
                      {/each}
                    </Select.Content>
                  </Select.Root>
                {:else}
                  <p class="text-muted-foreground text-xs">{actionLabel(item)}</p>
                {/if}
              </div>
            {/each}
          {/each}
        </div>
      </div>

      <div>
        <h3 class="mb-2.5 text-[13px] font-medium">What to do with those</h3>
        <div use:slidingChoices class={WELL} role="radiogroup" aria-label="What to do with those">
          {#each CHOICES as item (item.value)}
            {@const on = choice === item.value}
            <button
              type="button"
              role="radio"
              aria-checked={on}
              onclick={() => setChoice(item.value)}
              class="focus-visible:ring-ring flex min-h-11 w-full items-center gap-3 rounded-2xl px-3.5 py-2 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
            >
              <span class="min-w-0 flex-1">
                <span class="block text-[13px]">{item.title}</span>
                {#if item.hint}<span class="text-muted-foreground block text-xs">{item.hint}</span>{/if}
              </span>
              <Mark {on} />
            </button>
          {/each}
        </div>
      </div>
    {/if}

    {#if preview.proxy_tags.length > 0}
      <div class="flex items-center justify-between gap-4">
        <div>
          <div id="keep-servers" class="text-[13px] font-medium">Keep the servers</div>
          <div class="text-muted-foreground text-xs">They move to Added by hand and nothing else changes.</div>
        </div>
        <Switch
          aria-labelledby="keep-servers"
          checked={mode === "keep_as_manual"}
          onCheckedChange={(on) => {
            mode = on ? "keep_as_manual" : "delete_nodes";
            void replan();
          }}
        />
      </div>
    {/if}
    {#if mode === "delete_nodes" && plan?.error}
      <p class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-[13px] leading-5">{plan.error}</p>
    {/if}
  {/if}

  {#snippet footer()}
    <Button
      size="lg"
      class="bg-destructive hover:bg-destructive/85 text-white dark:text-background"
      disabled={loading || !preview || deleting || planning || (mode === "delete_nodes" && !!plan?.error)}
      onclick={() => void confirm()}
    >
      {#if deleting || planning}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={Delete02Icon} />{/if}
      Delete subscription
    </Button>
    <p class="text-muted-foreground text-center text-xs">You can undo this for a few seconds.</p>
  {/snippet}
</Panel>
