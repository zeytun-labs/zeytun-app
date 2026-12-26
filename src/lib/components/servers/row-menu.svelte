<script lang="ts">
  // One menu for the whole list: a menu per row would make a long list slow.
  import type { Snippet } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    CheckIcon,
    DashboardSpeed02Icon,
    Delete02Icon,
    InformationCircleIcon,
    PencilEdit02Icon,
    QrCodeIcon,
    ReloadIcon,
  } from "@hugeicons/core-free-icons";
  import * as ContextMenu from "$lib/components/ui/context-menu";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { groupName } from "$lib/core/groups";
  import { splitFlag } from "$lib/core/server-view";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { serversView as view } from "./view.svelte";
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { useCopied } from "$lib/composables/use-copied.svelte";
  import { coreProxyExportLink } from "$lib/core/api";

  let { children }: { children: Snippet } = $props();

  /** Tag of a server or group, or id of a subscription. */
  let target = $state<string | null>(null);
  let open = $state(false);
  const clip = useCopied();

  /** The menu stays up for a moment so "Copied" can be seen, then closes. */
  async function copyLink(text: () => Promise<string> | string) {
    if (await clip.copy(text, "Couldn't copy the link")) setTimeout(() => (open = false), 700);
    else open = false;
  }

  const proxy = $derived(profileStore.proxies.find((p) => p.tag === target));
  const policy = $derived(profileStore.profile?.policies.find((p) => p.tag === target));
  const source = $derived(subscriptionsStore.sources.find((s) => s.id === target));
  const inUse = $derived(profileStore.getDefaultPolicy()?.selected_member_tag === target);

  function remember(event: MouseEvent) {
    const row = (event.target as Element).closest<HTMLElement>("[data-row]");
    target = row?.dataset.row ?? null;
    // Between rows there is nothing to act on.
    if (!target) event.stopPropagation();
  }
</script>

{#snippet item(icon: typeof CheckIcon, text: string, run: () => void, disabled = false)}
  <ContextMenu.Item {disabled} onclick={run}>
    <HugeiconsIcon {icon} />
    {text}
  </ContextMenu.Item>
{/snippet}

{#snippet copyItem(text: () => Promise<string> | string)}
  <ContextMenu.Item closeOnSelect={false} onclick={() => void copyLink(text)}>
    <CopyMark copied={clip.copied} label="Copy link" iconClass="" />
  </ContextMenu.Item>
{/snippet}

{#snippet remove(run: () => void)}
  <ContextMenu.Separator />
  <ContextMenu.Item variant="destructive" onclick={run}>
    <HugeiconsIcon icon={Delete02Icon} />
    Delete
  </ContextMenu.Item>
{/snippet}

<ContextMenu.Root bind:open>
  <ContextMenu.Trigger>
    {#snippet child({ props })}
      <div {...props} class="flex min-h-full flex-col">
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div oncontextmenu={remember} class="flex flex-1 flex-col">{@render children()}</div>
      </div>
    {/snippet}
  </ContextMenu.Trigger>
  <ContextMenu.Content>
    {#if proxy}
      {@const { tag } = proxy}
      {@const chain = proxy.protocol === "chain"}
      {@render item(CheckIcon, chain ? "Use this group" : "Use this server", () => void view.use(tag), inUse || !proxy.enabled)}
      {@render item(DashboardSpeed02Icon, "Test", () => void view.test(tag), !profileStore.isRunning)}
      {#if chain}
        {@render item(PencilEdit02Icon, "Edit", () => (view.panel = { kind: "group-edit", tag }))}
      {:else}
        {#if proxy.origin === "subscription"}
          {@render item(PencilEdit02Icon, "Copy to edit", () => (view.panel = { kind: "server-copy", tag }))}
        {:else}
          {@render item(PencilEdit02Icon, "Edit", () => (view.panel = { kind: "server-edit", tag }))}
        {/if}
        {@render copyItem(() => coreProxyExportLink(tag))}
        {@render item(QrCodeIcon, "Show as a code", () => (view.panel = { kind: "server-share", tag }))}
      {/if}
      {@render remove(() => void view.deleteServer(tag, splitFlag(proxy.title).name))}
    {:else if policy}
      {@const { tag } = policy}
      {#if tag === DEFAULT_POLICY_TAG}
        {@render item(InformationCircleIcon, "Show", () => (view.panel = { kind: "group", tag }))}
      {:else}
        {@render item(CheckIcon, "Use this group", () => void view.use(tag), inUse)}
        {@render item(PencilEdit02Icon, "Edit", () => (view.panel = { kind: "group-edit", tag }))}
        {@render remove(() => void view.deleteGroup(tag, groupName(policy)))}
      {/if}
    {:else if source}
      {@const { id } = source}
      {@render item(ReloadIcon, "Update now", () => void view.updateSubscription(source), subscriptionsStore.isRefreshing(id))}
      {#if source.last_sync_summary}
        {@render item(InformationCircleIcon, "What changed", () => (view.panel = { kind: "subscription-changes", id }))}
      {/if}
      {@render item(PencilEdit02Icon, "Edit", () => (view.panel = { kind: "subscription-edit", id }))}
      {@render copyItem(() => source.settings.url)}
      {@render item(QrCodeIcon, "Show as a code", () => (view.panel = { kind: "subscription-share", id }))}
      {@render remove(() => (view.panel = { kind: "subscription-delete", id }))}
    {/if}
  </ContextMenu.Content>
</ContextMenu.Root>
