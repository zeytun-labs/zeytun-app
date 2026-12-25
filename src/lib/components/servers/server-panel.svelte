<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ArrowRight02Icon,
    Copy01Icon,
    DashboardSpeed02Icon,
    Delete02Icon,
    Link04Icon,
    PencilEdit02Icon,
    QrCodeIcon,
  } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { groupName, wayOf } from "$lib/core/groups";
  import { agoText, protocolLabel, splitFlag } from "$lib/core/server-view";
  import type { Proxy, ProxyPolicy } from "$lib/core/types";
  import { latencyStore } from "$lib/stores/latency.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import Flag from "./flag.svelte";
  import { WAY_ICONS, WELL } from "./look";
  import Panel from "./panel.svelte";
  import { serversView as view } from "./view.svelte";

  let { proxy, live }: { proxy: Proxy; live: Record<string, string> } = $props();

  const title = $derived(splitFlag(proxy.title));
  const source = $derived(subscriptionsStore.sources.find((s) => s.id === proxy.source_id));
  const fromSubscription = $derived(proxy.origin === "subscription");
  const testing = $derived(latencyStore.isTestingProxy(proxy.tag));
  const subtitle = $derived.by(() => {
    if (testing) return "Testing";
    const ms = latencyStore.getLatencyMs(proxy);
    if (ms === undefined) return "Not tested yet";
    const ago = agoText(latencyStore.testedAt[proxy.tag]);
    return `${ms ? `${ms} ms` : "No answer"}${ago ? `, tested ${ago}` : ""}`;
  });

  const facts = $derived(
    [
      ["Type", protocolLabel(proxy.protocol)],
      ["Address", proxy.config?.address ?? ""],
      ["Port", proxy.config?.port ? String(proxy.config.port) : ""],
      ["Transport", proxy.transport?.toUpperCase() ?? ""],
    ].filter(([, value]) => value),
  );

  const groups = $derived(
    (profileStore.profile?.policies ?? []).filter((p) => p.members?.includes(proxy.tag)),
  );
  const isMainChoice = $derived(
    profileStore.getDefaultPolicy()?.selected_member_tag === proxy.tag,
  );

  function groupHint(group: ProxyPolicy): string {
    const way = wayOf(group);
    if (way === "pick") {
      return group.selected_member_tag === proxy.tag ? "In use now" : "Ready if you pick it";
    }
    if (live[group.tag] === proxy.tag) return "In use now";
    if (way === "fastest") return "Ready if it is the fastest";
    if (way === "failover") return "Ready if the ones above it stop";
    return "Gets some of the connections";
  }
</script>

{#snippet link(icon: typeof Link04Icon, name: string, hint: string, onclick: () => void)}
  <button
    type="button"
    {onclick}
    class="hover:bg-muted/60 focus-visible:ring-ring flex h-13.5 w-full items-center gap-3 rounded-2xl px-3 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
  >
    <span class="bg-muted flex size-8 shrink-0 items-center justify-center rounded-[10px]">
      <HugeiconsIcon {icon} class="text-muted-foreground size-4.5" />
    </span>
    <span class="min-w-0 flex-1">
      <span class="block truncate text-[13px]">{name}</span>
      <span class="text-muted-foreground block truncate text-xs">{hint}</span>
    </span>
    <HugeiconsIcon icon={ArrowRight02Icon} class="text-muted-foreground size-4 shrink-0" />
  </button>
{/snippet}

<Panel title={title.name} {subtitle}>
  {#snippet icon()}<Flag flag={title.flag} large />{/snippet}
  {#snippet actions()}
    <Button
      variant="secondary"
      size="icon"
      aria-label="Test {title.name}"
      title={profileStore.isRunning ? "Test" : "Turn Zeytun on to test"}
      disabled={testing || !profileStore.isRunning}
      onclick={() => void view.test(proxy.tag)}
    >
      {#if testing}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={DashboardSpeed02Icon} />{/if}
    </Button>
  {/snippet}

  {#if !proxy.available}
    <p class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-[13px] leading-5">
      {source?.settings.name ?? "Its subscription"} no longer has this server. It stays here because something still uses it.
    </p>
  {/if}

  <dl class="flex flex-col gap-2.5 text-[13px]">
    {#each facts as [name, value] (name)}
      <div class="flex justify-between gap-6">
        <dt class="text-muted-foreground shrink-0">{name}</dt>
        <dd class="truncate select-text" title={value}>{value}</dd>
      </div>
    {/each}
  </dl>

  {#if source}
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Came with</h3>
      <div class={WELL}>
        {@render link(
          Link04Icon,
          source.settings.name,
          `Updated ${agoText(source.last_success_at) ?? "never"}`,
          () => view.open("subscriptions", { kind: "subscription", id: source.id }),
        )}
      </div>
    </div>
  {/if}

  {#if groups.length > 0}
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Groups that can use it</h3>
      <div class={WELL}>
        {#each groups as group (group.tag)}
          {@render link(WAY_ICONS[wayOf(group)], groupName(group), groupHint(group), () =>
            view.open("groups", { kind: "group", tag: group.tag }),
          )}
        {/each}
      </div>
    </div>
  {/if}

  {#snippet footer()}
    {#if !isMainChoice}
      <Button size="lg" disabled={!proxy.enabled || view.busy} onclick={() => void view.use(proxy.tag, DEFAULT_POLICY_TAG)}>
        Use this server
      </Button>
    {/if}
    <div class="flex gap-2">
      {#if fromSubscription}
        <Button variant="secondary" size="lg" class="flex-1" onclick={() => (view.panel = { kind: "server-copy", tag: proxy.tag })}>
          <HugeiconsIcon icon={Copy01Icon} />
          Copy to edit
        </Button>
      {:else}
        <Button variant="secondary" size="lg" class="flex-1" onclick={() => (view.panel = { kind: "server-edit", tag: proxy.tag })}>
          <HugeiconsIcon icon={PencilEdit02Icon} />
          Edit
        </Button>
      {/if}
      <Button variant="secondary" size="icon-lg" aria-label="Share {title.name}" title="Share" onclick={() => (view.panel = { kind: "server-share", tag: proxy.tag })}>
        <HugeiconsIcon icon={QrCodeIcon} />
      </Button>
      {#if !fromSubscription || !proxy.available}
        <Button
          variant="secondary"
          size="icon-lg"
          class="text-destructive hover:bg-destructive-tint"
          aria-label="Delete {title.name}"
          title="Delete"
          disabled={view.busy}
          onclick={() => void view.deleteServer(proxy.tag, title.name)}
        >
          <HugeiconsIcon icon={Delete02Icon} />
        </Button>
      {/if}
    </div>
    {#if fromSubscription}
      <p class="text-muted-foreground text-xs leading-4.5">
        Updating {source?.settings.name ?? "its subscription"} replaces its servers, so changes are made on a copy.
      </p>
    {/if}
  {/snippet}
</Panel>
