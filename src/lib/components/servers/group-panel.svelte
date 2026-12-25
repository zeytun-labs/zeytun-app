<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Delete02Icon, PencilEdit02Icon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { currentServer } from "$lib/core/current-server";
  import { draftOf, groupName, rulesUsing, wayInfo, wayOf } from "$lib/core/groups";
  import { countOf, splitFlag } from "$lib/core/server-view";
  import type { Proxy, ProxyPolicy } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Latency from "./latency.svelte";
  import { WAY_ICONS } from "./look";
  import OrderList from "./order-list.svelte";
  import Panel from "./panel.svelte";
  import PickList from "./pick-list.svelte";
  import ShareList from "./share-list.svelte";
  import { serversView as view } from "./view.svelte";

  let {
    policy = null,
    chain = null,
    live,
  }: {
    policy?: ProxyPolicy | null;
    /** Servers in a row are saved as a server, not a group. */
    chain?: Proxy | null;
    live: Record<string, string>;
  } = $props();

  const tag = $derived(policy?.tag ?? chain?.tag ?? "");
  const isMain = $derived(tag === DEFAULT_POLICY_TAG);
  const name = $derived(policy ? groupName(policy) : splitFlag(chain?.title ?? "").name);
  const way = $derived(policy ? wayOf(policy) : "row");
  const info = $derived(wayInfo(way));
  const members = $derived(policy ? (policy.members ?? []) : (chain?.config?.proxies ?? []));
  const rules = $derived(rulesUsing(profileStore.profile, tag));
  const inUse = $derived(
    profileStore.getDefaultPolicy()?.selected_member_tag === tag,
  );
  const now = $derived(policy ? (live[tag] ?? null) : null);
  // Groups come first in the main group; there are fewer of them.
  const ordered = $derived.by(() => {
    if (!isMain) return members;
    const servers = new Set(profileStore.proxies.map((p) => p.tag));
    return [...members.filter((t) => !servers.has(t)), ...members.filter((t) => servers.has(t))];
  });
  const lastServer = $derived(
    profileStore.proxies.find((p) => p.tag === members[members.length - 1]),
  );
  const chosen = $derived(
    way === "pick" ? (policy?.selected_member_tag ?? null) : now,
  );
  const nowName = $derived.by(() => {
    const server = currentServer(profileStore.profile, live, tag);
    return server?.proxy ? splitFlag(server.name).name : null;
  });
</script>

<Panel
  title={name}
  subtitle={rules ? `Used by ${countOf(rules, "rule")}` : isMain ? "Used when no rule decides otherwise" : "No rule uses it"}
>
  {#snippet actions()}
    {#if !isMain}
      <Button
        variant="secondary"
        size="icon"
        aria-label="Edit {name}"
        title="Edit"
        onclick={() => (view.panel = { kind: "group-edit", tag })}
      >
        <HugeiconsIcon icon={PencilEdit02Icon} />
      </Button>
    {/if}
  {/snippet}

  <div>
    <h3 class="mb-2.5 text-[13px] font-medium">How it chooses</h3>
    <div class="bg-background border-border flex items-center gap-3 rounded-[20px] border px-4 py-3">
      <HugeiconsIcon icon={WAY_ICONS[way]} class="text-muted-foreground size-5 shrink-0" />
      <div class="min-w-0">
        <div class="text-[13px]">{info.label}</div>
        <div class="text-muted-foreground text-xs">{info.hint}</div>
      </div>
    </div>
  </div>

  {#if way === "row"}
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">The path</h3>
      <OrderList tags={members} path />
    </div>
    <dl class="flex flex-col gap-2.5 text-[13px]">
      <div class="flex justify-between gap-4">
        <dt class="text-muted-foreground">Whole path</dt>
        <dd><Latency proxy={chain} /></dd>
      </div>
      {#if lastServer}
        <div class="flex justify-between gap-4">
          <dt class="text-muted-foreground truncate">{splitFlag(lastServer.title).name} alone</dt>
          <dd class="shrink-0"><Latency proxy={lastServer} /></dd>
        </div>
      {/if}
    </dl>
    <p class="text-muted-foreground text-[13px] leading-5">
      More private, but slower. If one server stops, the whole path stops.
    </p>
  {:else if way === "share" && policy}
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Share for each server</h3>
      <ShareList tags={members} weights={draftOf(policy).weights} />
    </div>
    <p class="text-muted-foreground text-[13px] leading-5">A server that stops working is skipped.</p>
  {:else if way === "failover"}
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Order</h3>
      <OrderList tags={members} current={now} />
    </div>
  {:else}
    <div>
      <div class="mb-2.5 flex items-baseline justify-between gap-3">
        <h3 class="text-[13px] font-medium">{way === "pick" ? "Server" : "Servers"}</h3>
        {#if way === "fastest"}
          <span class="text-muted-foreground truncate text-xs">
            {nowName ? `${nowName} now` : "Picks one when Zeytun is on"}
          </span>
        {/if}
      </div>
      <PickList
        tags={ordered}
        label="Servers in {name}"
        chosen={(item) => item === chosen}
        onpick={way === "pick"
          ? (item) => {
              if (item !== chosen) void view.use(item, tag);
            }
          : undefined}
      />
    </div>
  {/if}

  {#snippet footer()}
    {#if !isMain}
      {#if inUse}
        <p class="text-muted-foreground text-center text-xs">The main group uses it now</p>
      {:else}
        <Button variant="secondary" size="lg" disabled={view.busy} onclick={() => void view.use(tag)}>
          Use this group
        </Button>
      {/if}
      <Button
        variant="ghost"
        class="text-destructive hover:text-destructive hover:bg-destructive-tint [&_svg]:text-destructive self-start"
        disabled={view.busy}
        onclick={() => void (chain ? view.deleteServer(tag, name) : view.deleteGroup(tag, name))}
      >
        <HugeiconsIcon icon={Delete02Icon} />
        Delete group
      </Button>
    {/if}
  {/snippet}
</Panel>
