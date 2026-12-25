<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Tick02Icon, UnfoldMoreIcon } from "@hugeicons/core-free-icons";
  import * as Command from "$lib/components/ui/command";
  import * as Popover from "$lib/components/ui/popover";
  import * as Tabs from "$lib/components/ui/tabs";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import {
    coreSelectPolicyMember,
    coreSetMode,
  } from "$lib/core/api";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { useLivePicks } from "$lib/composables/use-live-picks.svelte";
  import { currentServer } from "$lib/core/current-server";
  import type { OutboundMode } from "$lib/core/types";
  import { latencyStore } from "$lib/stores/latency.svelte";
  import { powerStore } from "$lib/stores/power.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";
  import { formatLatency, getLatencyColor } from "$lib/utils";
  import HomeCard from "./home-card.svelte";

  const profile = $derived(profileStore.profile);
  const mode = $derived(profileStore.outboundMode);

  const picks = useLivePicks();
  const server = $derived(currentServer(profile, picks.live));
  const hasServers = $derived((profile?.proxies.length ?? 0) > 0);
  const latency = $derived(
    server?.proxy ? latencyStore.getLatencyMs(server.proxy) : undefined,
  );
  const testing = $derived(
    server?.proxy ? latencyStore.isTestingProxy(server.proxy.tag) : false,
  );

  // Measure once per server while on.
  let measured = "";
  $effect(() => {
    const proxy = server?.proxy;
    if (!profileStore.isRunning) {
      measured = "";
      return;
    }
    if (!proxy || measured === proxy.tag) return;
    measured = proxy.tag;
    void latencyStore.runUrlTestSingle(proxy);
  });

  const ruleCount = $derived(
    profile?.rules.filter((rule) => rule.enabled !== false && rule.kind !== "FINAL").length ?? 0,
  );
  const modeLine = $derived(
    mode === "rule"
      ? `${ruleCount} ${ruleCount === 1 ? "rule decides" : "rules decide"} what goes through the server`
      : mode === "global"
        ? "Everything goes through the server"
        : "Nothing goes through the server",
  );

  let changingMode = $state(false);
  async function setMode(next: string) {
    if (next === mode || changingMode) return;
    changingMode = true;
    try {
      await coreSetMode(next as OutboundMode);
    } catch (error) {
      appToast.error(error, { title: "Couldn't change it" });
    } finally {
      await profileStore.refresh().catch(() => {});
      changingMode = false;
    }
  }

  let pickerOpen = $state(false);
  const groups = $derived(profileStore.visiblePolicies);
  const servers = $derived(
    profile?.proxies.filter((proxy) => proxy.enabled && proxy.available) ?? [],
  );
  const selectedTag = $derived(
    profileStore.getDefaultPolicy()?.selected_member_tag ?? null,
  );

  async function select(tag: string) {
    pickerOpen = false;
    if (tag === selectedTag) return;
    try {
      await coreSelectPolicyMember(DEFAULT_POLICY_TAG, tag);
      await profileStore.refresh();
    } catch (error) {
      appToast.error(error, { title: "Couldn't change the server" });
    }
  }
</script>

{#snippet choice(tag: string, name: string, hint: string)}
  <Command.Item
    value={tag}
    keywords={[name]}
    data-checked={tag === selectedTag}
    onSelect={() => void select(tag)}
    class="[&_.cn-command-item-indicator]:hidden"
  >
    <span class="min-w-0 flex-1 truncate">{name}</span>
    {#if hint}
      <span class="text-muted-foreground shrink-0 text-xs">{hint}</span>
    {/if}
    {#if tag === selectedTag}
      <HugeiconsIcon icon={Tick02Icon} class="text-primary" />
    {/if}
  </Command.Item>
{/snippet}

<HomeCard
  label="Server"
  class="min-h-33 shrink-0 flex-row items-center justify-between gap-6 px-5 py-4"
>
  <div class="min-w-0 flex-1">
    <div class="text-muted-foreground text-[13px]">Server</div>
    {#if hasServers}
      <Popover.Root bind:open={pickerOpen}>
        <Popover.Trigger
          class="focus-visible:ring-ring hover:bg-muted -ms-2 mt-0.5 flex max-w-full items-center gap-2 rounded-xl px-2 py-1 outline-none focus-visible:ring-2"
          aria-label={`Change server, now ${server?.name ?? "none"}`}
        >
          <span class="truncate text-xl font-semibold tracking-tight">
            {server?.name ?? "Pick a server"}
          </span>
          <HugeiconsIcon
            icon={UnfoldMoreIcon}
            class="text-muted-foreground size-4 shrink-0"
          />
        </Popover.Trigger>
        <Popover.Content align="start" class="w-80 p-0">
          <Command.Root>
            <Command.Input placeholder="Search servers" />
            <Command.List class="max-h-80">
              <Command.Empty>No server with that name</Command.Empty>
              {#if groups.length > 0}
                <Command.Group heading="Groups">
                  {#each groups as group (group.tag)}
                    {@render choice(
                      group.tag,
                      group.name,
                      `${group.members?.length ?? 0} servers`,
                    )}
                  {/each}
                </Command.Group>
              {/if}
              {#if servers.length > 0}
                <Command.Group heading="Servers">
                  {#each servers as proxy (proxy.tag)}
                    {@const ms = latencyStore.getLatencyMs(proxy)}
                    {@render choice(
                      proxy.tag,
                      proxy.title,
                      ms === undefined ? "" : formatLatency(ms),
                    )}
                  {/each}
                </Command.Group>
              {/if}
            </Command.List>
          </Command.Root>
        </Popover.Content>
      </Popover.Root>
      <div class="text-muted-foreground mt-0.5 flex h-5 items-center gap-1.5 text-[13px] whitespace-nowrap">
        {#if server?.group}
          <span class="truncate">{server.group} group</span>
          <span aria-hidden="true">·</span>
        {/if}
        {#if !server}
          <span>Nothing is picked yet</span>
        {:else if !powerStore.isOn}
          <span>measured when on</span>
        {:else if testing}
          <Spinner class="size-3" />
          <span>measuring</span>
        {:else if server.proxy}
          <button
            type="button"
            title="Measure again"
            onclick={() => server?.proxy && void latencyStore.runUrlTestSingle(server.proxy)}
            class="focus-visible:ring-ring rounded outline-none hover:underline focus-visible:ring-2 {latency === undefined
              ? ''
              : getLatencyColor(latency)}"
          >
            {latency === undefined
              ? "Measure"
              : latency === null
                ? "Not answering"
                : formatLatency(latency)}
          </button>
        {:else if server.name !== "Direct"}
          <span>picks the server by itself</span>
        {/if}
      </div>
    {:else}
      <div class="mt-1 text-xl font-semibold tracking-tight">No servers yet</div>
      <Button href="/policy?add" size="sm" class="mt-2">Add a server</Button>
    {/if}
  </div>

  <div class="flex shrink-0 flex-col items-end gap-2">
    <Tabs.Root value={mode} onValueChange={(value) => void setMode(value)}>
      <Tabs.List class="h-8!" aria-label="What goes through the server">
        <Tabs.Trigger value="rule" class="px-3 text-xs">By rules</Tabs.Trigger>
        <Tabs.Trigger value="global" class="px-3 text-xs">All traffic</Tabs.Trigger>
        <Tabs.Trigger value="direct" class="px-3 text-xs">Direct</Tabs.Trigger>
      </Tabs.List>
    </Tabs.Root>
    <p class="text-muted-foreground max-w-66 text-end text-xs">{modeLine}</p>
  </div>
</HomeCard>
