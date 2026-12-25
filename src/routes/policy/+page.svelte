<script lang="ts">
  import { onMount } from "svelte";
  import { readText } from "@tauri-apps/plugin-clipboard-manager";
  import {
    coreProxyImportLink,
    coreProxyCreate,
    coreSetMode,
    coreUpdateProxy,
    coreDeleteProxy,
    coreCreatePolicy,
    coreUpdatePolicy,
    coreDeletePolicy,
    coreDeleteUndo,
    coreSelectPolicyMember,
  } from "$lib/core/api";
  import type {
    OutboundDeleteOutcome,
    OutboundMode,
    Proxy,
    ProxyPolicy,
    ProxyPolicyType,
    ProxyServerConfig,
  } from "$lib/core/types";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";

  import { profileStore } from "$lib/stores/profile.svelte";
  import { latencyStore } from "$lib/stores/latency.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { useAsyncAction } from "$lib/composables/use-async-action.svelte";
  import { toast } from "svelte-sonner";
  import { offerUndo } from "$lib/undo";
  import { describeDeleteChanges } from "$lib/core/undo-delete";

  import * as Tabs from "$lib/components/ui/tabs";
  import PolicyHeader from "$lib/components/policy/policy-header.svelte";
  import OutboundModeTabs from "$lib/components/policy/outbound-mode.svelte";
  import PolicyGrid from "$lib/components/policy/policy-grid.svelte";
  import ProxyGrid from "$lib/components/policy/proxy-grid.svelte";
  import ProxySheet from "$lib/components/policy/proxy-sheet.svelte";
  import PolicySheet from "$lib/components/policy/policy-sheet.svelte";
  import ProxyChainSheet from "$lib/components/policy/proxy-chain-sheet.svelte";
  import SubscriptionList from "$lib/components/policy/subscription-list.svelte";
  import SubscriptionSheet from "$lib/components/policy/subscription-sheet.svelte";
  import type { SubscriptionSource, SubscriptionSettings } from "$lib/core/types";
  import { Skeleton } from "$lib/components/ui/skeleton/index.js";
  import * as AlertDialog from "$lib/components/ui/alert-dialog/index.js";
  import Spinner from "$lib/components/ui/spinner/spinner.svelte";

  // Dialogs
  type DialogKind =
    | "proxy"
    | "edit"
    | "policy"
    | "edit-policy"
    | "chain"
    | "edit-chain";
  let dialogOpen = $state(false);
  let dialogKind = $state<DialogKind>("proxy");
  let activeProxy = $state<Proxy | null>(null);
  let activePolicy = $state<ProxyPolicy | null>(null);

  // Main page tab: "proxies" (default) or "subscriptions"
  let currentTab = $state<"proxies" | "subscriptions">("proxies");

  // Subscription sheet state
  let subscriptionSheetOpen = $state(false);
  let subscriptionSheetMode = $state<"create" | "edit">("create");
  let activeSubscriptionSource = $state<SubscriptionSource | null>(null);

  // Proxy-delete confirmation. The backend does the real rule check and repoints
  // any dependent rules to Direct (Option A); the dialog message is generic.
  let deleteProxyOpen = $state(false);
  let proxyToDelete = $state<Proxy | null>(null);

  const action = useAsyncAction();

  // --- Derived ---
  const activeProfile = $derived(profileStore.activeProfile);
  const visibleProxies = $derived(profileStore.proxies);
  const proxySections = $derived.by(() => {
    type ProxySection = {
      id: string;
      title: string;
      kind: "subscription" | "manual";
      proxies: Proxy[];
    };

    const sources = subscriptionsStore.sources;
    const sections: ProxySection[] = sources.map((source) => ({
      id: source.id,
      title: source.settings.name,
      kind: "subscription",
      proxies: visibleProxies.filter(
        (proxy) => proxy.origin === "subscription" && proxy.source_id === source.id,
      ),
    }));
    const otherSubscriptionProxies = visibleProxies.filter(
      (proxy) =>
        proxy.origin === "subscription" &&
        !sources.some((source) => source.id === proxy.source_id),
    );

    if (otherSubscriptionProxies.length > 0) {
      sections.push({
        id: "other-subscriptions",
        title: "Other subscriptions",
        kind: "subscription",
        proxies: otherSubscriptionProxies,
      });
    }

    const manualProxies = visibleProxies.filter((proxy) => proxy.origin === "manual");
    if (manualProxies.length > 0 || sections.length === 0) {
      sections.push({
        id: "manual",
        title: "Manual proxies",
        kind: "manual",
        proxies: manualProxies,
      });
    }

    return sections;
  });
  const canSelectProxy = $derived(profileStore.outboundMode === "global" || profileStore.outboundMode === "rule");

  // --- Lifecycle ---
  onMount(async () => {
    await action.run(async () => {
      await profileStore.load();
      await latencyStore.fetchLatenciesOnLoad();
      await subscriptionsStore.load();
    });
  });

  $effect(() => {
    const id = profileStore.activeProfileId;
    if (id && id !== subscriptionsStore.activeProfileId) {
      void subscriptionsStore.load(id);
    }
  });

  // --- Actions ---
  async function selectOutboundMode(mode: OutboundMode) {
    await action.run(async () => {
      await coreSetMode(mode);
      await profileStore.refresh();
    });
  }

  async function selectPolicyMemberAction(
    policyTag: string,
    memberTag: string,
  ) {
    await action.run(async () => {
      await coreSelectPolicyMember(policyTag, memberTag);
      await profileStore.refresh();
    });
  }

  function selectProxy(proxyTag: string) {
    selectPolicyMemberAction(DEFAULT_POLICY_TAG, proxyTag);
  }

  function selectPolicy(policyTag: string) {
    const p = profileStore.profile?.policies.find(
      (x) => x.tag === DEFAULT_POLICY_TAG,
    );
    const memberTag =
      policyTag === DEFAULT_POLICY_TAG
        ? (p?.selected_member_tag ?? DEFAULT_POLICY_TAG)
        : policyTag;
    selectPolicyMemberAction(DEFAULT_POLICY_TAG, memberTag);
  }

  function handleProxyClick(proxy: Proxy) {
    if (canSelectProxy && proxy.enabled) {
      selectProxy(proxy.tag);
    }
  }

  function handlePolicyClick(policy: ProxyPolicy) {
    if (canSelectProxy) {
      selectPolicy(policy.tag);
    }
  }

  function deriveSubscriptionName(urlStr: string): string {
    try {
      const parsed = new URL(urlStr);
      if (parsed.hash && parsed.hash.length > 1) {
        const decoded = decodeURIComponent(parsed.hash.slice(1)).trim();
        if (decoded) return decoded;
      }
      if (parsed.hostname) {
        return parsed.hostname;
      }
    } catch {}
    return "Subscription";
  }

  async function importSubscriptionFromClipboard(providedText?: string) {
    await action.run(async () => {
      const text =
        typeof providedText === "string" ? providedText : await readText();
      const urls = text
        .split("\n")
        .map((l) => l.trim())
        .filter((l) => l.startsWith("http://") || l.startsWith("https://"));

      if (urls.length === 0) {
        throw new Error(
          "No subscription URLs found in clipboard. (Must start with http:// or https://)",
        );
      }

      let addedCount = 0;
      for (const url of urls) {
        try {
          const name = deriveSubscriptionName(url);
          const created = await subscriptionsStore.create({
            name,
            url,
            enabled: true,
            auto_update: true,
            update_interval_hours: 24,
          });
          addedCount++;
          void subscriptionsStore.refresh(created.id).catch(() => {});
        } catch (e: any) {
          console.error("Failed to import subscription:", e);
        }
      }

      if (addedCount === 0) {
        throw new Error("Failed to add subscription source.");
      }
    }, "Subscription imported from clipboard.");
  }

  async function importFromClipboard(providedText?: string) {
    if (currentTab === "subscriptions") {
      await importSubscriptionFromClipboard(providedText);
      return;
    }

    await action.run(async () => {
      const text =
        typeof providedText === "string" ? providedText : await readText();
      const links = text
        .split("\n")
        .map((l) => l.trim())
        .filter((l) => l.includes("://"));
      if (links.length === 0)
        throw new Error("No proxy links found in clipboard.");

      for (const link of links) {
        try {
          await coreProxyImportLink(link);
        } catch {
          /* ignore individual failures */
        }
      }
      await profileStore.refresh();
      profileStore.pendingRestart = true;
    }, "Proxies imported from clipboard.");
  }

  function handlePaste(e: ClipboardEvent) {
    // Ignore if typing in an input
    if (
      e.target instanceof HTMLInputElement ||
      e.target instanceof HTMLTextAreaElement ||
      (e.target as HTMLElement).isContentEditable
    ) {
      return;
    }

    const text = e.clipboardData?.getData("text/plain");
    if (text) {
      e.preventDefault();
      importFromClipboard(text);
    }
  }

  // --- Delete actions ---
  // The backend resolves everything that used the deleted outbound and says what
  // it changed; the toast repeats that and offers Undo.
  function offerOutboundUndo(name: string, outcome: OutboundDeleteOutcome) {
    offerUndo({
      what: `"${name}"`,
      description: describeDeleteChanges(outcome.changes),
      undo: async () => {
        await coreDeleteUndo(outcome.undo_token);
        await profileStore.refresh();
        profileStore.pendingRestart = true;
      },
    });
  }

  function requestDeleteProxy(proxy: Proxy) {
    proxyToDelete = proxy;
    deleteProxyOpen = true;
  }

  async function confirmDeleteProxy() {
    if (!proxyToDelete) return;
    const { tag, title } = proxyToDelete;
    await action.run(async () => {
      const outcome = await coreDeleteProxy(tag);
      await profileStore.refresh();
      profileStore.pendingRestart = true;
      deleteProxyOpen = false;
      proxyToDelete = null;
      offerOutboundUndo(title, outcome);
    });
  }

  async function deletePolicy(policy: ProxyPolicy) {
    await action.run(async () => {
      const outcome = await coreDeletePolicy(policy.tag);
      await profileStore.refresh();
      profileStore.pendingRestart = true;
      offerOutboundUndo(policy.name || policy.tag, outcome);
    });
  }

  // --- Dialog saving ---
  async function saveProxy(config: ProxyServerConfig, title: string) {
    if (dialogKind === "proxy" || dialogKind === "chain") {
      await action.run(async () => {
        await coreProxyCreate({
          title: title || config.name || "New Proxy",
          config,
        });
        await profileStore.refresh();
        profileStore.pendingRestart = true;
        dialogOpen = false;
      });
    } else if (dialogKind === "edit" || dialogKind === "edit-chain") {
      if (!activeProxy) return;
      const proxyId = activeProxy.tag;
      await action.run(async () => {
        await coreUpdateProxy({
          tag: proxyId,
          title: title || undefined,
          config,
        });
        await profileStore.refresh();
        profileStore.pendingRestart = true;
        dialogOpen = false;
      });
    }
  }

  async function saveProxyChain(data: { name: string; proxies: string[] }) {
    const config: ProxyServerConfig = {
      tag: "", // backend allocates this
      name: data.name,
      address: "",
      port: 0,
      type: "chain",
      proxies: data.proxies,
    };
    await saveProxy(config, data.name);
  }

  async function savePolicy(
    name: string,
    type: ProxyPolicyType,
    members: string[],
    strategy?: string | null,
    tolerance_ms?: number | null,
    weights?: number[] | null,
  ) {
    if (!name.trim()) return;
    if (members.length === 0) {
      toast.error("Please select at least one member for the policy.");
      return;
    }
    if (dialogKind === "policy") {
      await action.run(async () => {
        await coreCreatePolicy({
          name: name.trim(),
          kind: type,
          members,
          selected_member_tag: type === "selector" ? members[0] : null,
          tolerance_ms:
            type === "balancer" || type === "urltest"
              ? (tolerance_ms ?? null)
              : null,
          strategy:
            type === "balancer" ? ((strategy as any) ?? "round-robin") : null,
          weights:
            type === "balancer" && strategy === "weighted"
              ? (weights ?? null)
              : null,
        });
        await profileStore.refresh();
        profileStore.pendingRestart = true;
        dialogOpen = false;
      });
    } else if (dialogKind === "edit-policy") {
      if (!activePolicy) return;
      await action.run(async () => {
        await coreUpdatePolicy({
          tag: activePolicy!.tag,
          name: name.trim(),
          kind: type,
          members,
          tolerance_ms: type === "balancer" ? (tolerance_ms ?? null) : null,
          strategy:
            type === "balancer" ? ((strategy as any) ?? "round-robin") : null,
          weights:
            type === "balancer" && strategy === "weighted"
              ? (weights ?? null)
              : null,
        });
        await profileStore.refresh();
        profileStore.pendingRestart = true;
        dialogOpen = false;
      });
    }
  }

  // --- Latency Tests ---
  async function runUrlTestAll() {
    await action.run(async () => {
      const err = await latencyStore.runUrlTestAll(visibleProxies);
      if (err) throw new Error(err);
    });
  }

  async function runUrlTestSingle(proxy: Proxy) {
    await action.run(async () => {
      const err = await latencyStore.runUrlTestSingle(proxy);
      if (err) throw new Error(err);
    });
  }

  function openProxyDialog(
    kind: "proxy" | "edit" | "chain" | "edit-chain",
    proxy: Proxy | null = null,
  ) {
    dialogKind = kind;
    activeProxy = proxy;
    dialogOpen = true;
  }

  function openPolicyDialog(
    kind: "policy" | "edit-policy",
    policy: ProxyPolicy | null = null,
  ) {
    dialogKind = kind;
    activePolicy = policy;
    dialogOpen = true;
  }

  function openSubscriptionDialog(
    mode: "create" | "edit",
    source: SubscriptionSource | null = null,
  ) {
    subscriptionSheetMode = mode;
    activeSubscriptionSource = source;
    subscriptionSheetOpen = true;
  }

  async function handleSaveSubscription(settings: SubscriptionSettings) {
    await action.run(async () => {
      if (subscriptionSheetMode === "create") {
        const created = await subscriptionsStore.create(settings);
        toast.success("Subscription source added");
        void subscriptionsStore.refresh(created.id).catch(() => {});
      } else if (activeSubscriptionSource) {
        await subscriptionsStore.update(activeSubscriptionSource.id, settings);
        toast.success("Subscription source updated");
      }
    });
  }

  async function handleRefreshAllSubscriptions() {
    try {
      const results = await subscriptionsStore.refreshAll();
      const failed = results.filter((r) => r.status === "failed");
      const description = results.every((result) => result.status === "accepted" && result.summary && result.summary.proxies_added === 0 && result.summary.proxies_removed === 0)
        ? "No proxy configuration changes."
        : undefined;
      if (failed.length > 0) {
        toast.warning(`Refreshed with ${failed.length} failure(s)`, { description });
      } else {
        toast.success("All subscriptions refreshed", { description });
      }
    } catch (e: any) {
      toast.error(`Refresh all failed: ${e?.message ?? e}`);
    }
  }
</script>

<svelte:window onpaste={handlePaste} />

<div class="flex flex-1 flex-col gap-6 pb-8">
  <PolicyHeader
    testingAll={latencyStore.testingAll}
    isRunning={profileStore.isRunning}
    onTestAll={runUrlTestAll}
    onAddProxy={() => openProxyDialog("proxy")}
    onAddPolicy={() => openPolicyDialog("policy")}
    onAddProxyChain={() => openProxyDialog("chain")}
    onAddSubscription={() => openSubscriptionDialog("create")}
    onImportClipboard={importFromClipboard}
    onRefreshAllSubscriptions={handleRefreshAllSubscriptions}
    refreshingSubscriptions={subscriptionsStore.refreshingAll}
    bind:currentTab
  >
    <OutboundModeTabs
      mode={profileStore.outboundMode}
      onSelectMode={selectOutboundMode}
    />
  </PolicyHeader>

  {#if currentTab === "subscriptions"}
    <div class="motion-safe:animate-in motion-safe:fade-in motion-safe:duration-200">
      <SubscriptionList
        onEdit={(source) => openSubscriptionDialog("edit", source)}
        onAdd={() => openSubscriptionDialog("create")}
      />
    </div>
  {:else if profileStore.loading}
    <div class="flex flex-col gap-6 w-full animate-in fade-in duration-500">
      <div class="flex flex-col gap-3">
        <Skeleton class="h-6 w-32" />
        <div class="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-4">
          {#each Array(4) as _}
            <div class="rounded-3xl border border-border/40 bg-card/40 p-4 flex flex-col justify-between h-24">
              <div class="flex items-center justify-between">
                <Skeleton class="h-4 w-28" />
                <Skeleton class="size-5 rounded-md" />
              </div>
              <Skeleton class="h-3 w-16" />
            </div>
          {/each}
        </div>
      </div>
      <div class="flex flex-col gap-3">
        <Skeleton class="h-6 w-32" />
        <div
          class="grid grid-cols-1 gap-2 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4"
        >
          {#each Array(4) as _}
            <div class="rounded-3xl border border-border/40 bg-card/40 p-4 flex flex-col justify-between h-24">
              <div class="flex items-center justify-between">
                <Skeleton class="h-4 w-24" />
                <Skeleton class="h-4 w-12 rounded-full" />
              </div>
              <Skeleton class="h-3 w-20" />
            </div>
          {/each}
        </div>
      </div>
    </div>
  {:else if profileStore.profile && activeProfile}
    <div class="flex flex-col gap-6 motion-safe:animate-in motion-safe:fade-in motion-safe:duration-200">
      <PolicyGrid
        policies={profileStore.visiblePolicies}
        {canSelectProxy}
        groupName={activeProfile.name}
        onPolicyClick={handlePolicyClick}
        onSelectPolicy={selectPolicy}
        onSelectMember={(policyTag, memberTag) =>
          selectPolicyMemberAction(policyTag, memberTag)}
        onEditPolicy={(policy) => openPolicyDialog("edit-policy", policy)}
        onDeletePolicy={deletePolicy}
      />

      {#each proxySections as section (section.id)}
        <ProxyGrid
          sectionId={section.id}
          proxies={section.proxies}
          allProxies={visibleProxies}
          sectionTitle={section.title}
          sectionKind={section.kind}
          {canSelectProxy}
          onProxyClick={handleProxyClick}
          onEditProxy={(proxy) =>
            openProxyDialog(
              proxy.protocol === "chain" ? "edit-chain" : "edit",
              proxy,
            )}
          onSelectProxy={selectProxy}
          onTestProxy={runUrlTestSingle}
          onDeleteProxy={requestDeleteProxy}
          onAddProxy={() => openProxyDialog("proxy")}
        />
      {/each}
    </div>
  {:else}
    <div
      class="text-muted-foreground flex flex-1 items-center justify-center py-12 text-sm"
    >
      No profile loaded.
    </div>
  {/if}
</div>

{#if dialogKind === "proxy" || dialogKind === "edit"}
  <ProxySheet
    bind:open={dialogOpen}
    mode={dialogKind === "proxy" ? "create" : "edit"}
    proxy={activeProxy}
    saving={action.saving}
    onSave={saveProxy}
  />
{:else if dialogKind === "chain" || dialogKind === "edit-chain"}
  <ProxyChainSheet
    bind:open={dialogOpen}
    mode={dialogKind === "chain" ? "create" : "edit"}
    proxy={activeProxy}
    allProxies={visibleProxies}
    saving={action.saving}
    onSave={saveProxyChain}
  />
{:else if dialogKind === "policy" || dialogKind === "edit-policy"}
  <PolicySheet
    bind:open={dialogOpen}
    mode={dialogKind === "policy" ? "create" : "edit"}
    policy={activePolicy}
    proxies={visibleProxies}
    saving={action.saving}
    onSave={savePolicy}
  />
{/if}

<SubscriptionSheet
  bind:open={subscriptionSheetOpen}
  mode={subscriptionSheetMode}
  source={activeSubscriptionSource}
  saving={action.saving}
  onSave={handleSaveSubscription}
/>

<AlertDialog.Root bind:open={deleteProxyOpen}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>Delete proxy?</AlertDialog.Title>
      <AlertDialog.Description>
        Rules that use this proxy will use Global Proxy instead. You can undo
        this for a few seconds.
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <AlertDialog.Action
        onclick={confirmDeleteProxy}
        disabled={action.saving}
        class="bg-destructive text-destructive-foreground hover:bg-destructive/90 w-18"
      >
        {#if action.saving}
          <Spinner class="border-white/30 border-t-white" />
        {:else}
          Delete
        {/if}
      </AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
