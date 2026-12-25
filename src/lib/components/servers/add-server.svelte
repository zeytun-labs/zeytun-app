<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ClipboardPasteIcon,
    Link04Icon,
    PencilEdit02Icon,
    Tick02Icon,
  } from "@hugeicons/core-free-icons";
  import { readText } from "@tauri-apps/plugin-clipboard-manager";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import * as Select from "$lib/components/ui/select";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Textarea } from "$lib/components/ui/textarea";
  import { countOf, protocolLabel, readPasted, splitFlag } from "$lib/core/server-view";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { appToast } from "$lib/toast";
  import { addPasted } from "./add";
  import Flag from "./flag.svelte";
  import { FIELD } from "./look";
  import Panel from "./panel.svelte";
  import { serversView as view } from "./view.svelte";

  let { initial = "" }: { initial?: string } = $props();

  let text = $state("");
  // Also a paste elsewhere on the page while this panel is open.
  $effect(() => {
    if (initial) text = initial;
  });

  const read = $derived(readPasted(text));
  const servers = $derived(read.items.filter((item) => item.kind === "server"));
  const subscriptions = $derived(read.items.filter((item) => item.kind === "subscription"));
  const only = $derived(read.items.length === 1 ? read.items[0] : null);

  // The name follows the link until it is typed over.
  let typedName = $state<{ for: string; name: string } | null>(null);
  const name = $derived(typedName && typedName.for === text ? typedName.name : (only?.name ?? ""));

  let group = $state("");
  const groups = $derived(profileStore.visiblePolicies);
  const groupLabel = $derived(groups.find((g) => g.tag === group)?.name ?? "Main group");

  async function paste() {
    try {
      text = (await readText()) ?? "";
    } catch (error) {
      appToast.error(error, { title: "Couldn't read the clipboard" });
    }
  }

  async function add() {
    const { servers: addedServers, subscriptions: addedSubscriptions, failed, problem } = await addPasted(
      read.items,
      { name, group },
    );
    const total = addedServers.length + addedSubscriptions.length;
    if (failed > 0) {
      appToast.error(problem, {
        title: total ? `${countOf(failed, "link")} could not be added` : "Couldn't add it",
      });
    }
    if (total === 0) return;
    if (failed === 0 && addedServers.length > 0) {
      appToast.success(addedServers.length === 1 ? "Server added" : `${addedServers.length} servers added`);
    }
    for (const id of addedSubscriptions) {
      const source = subscriptionsStore.sources.find((s) => s.id === id);
      if (source) void view.updateSubscription(source);
    }
    if (addedSubscriptions.length > 0) {
      view.open("subscriptions", { kind: "subscription", id: addedSubscriptions[0] });
    } else {
      view.filter = null;
      view.open("servers", { kind: "server", tag: addedServers[0] });
    }
  }

  const summary = $derived(
    [
      servers.length && countOf(servers.length, "server"),
      subscriptions.length && countOf(subscriptions.length, "subscription"),
    ]
      .filter(Boolean)
      .join(" and "),
  );
</script>

<Panel
  title="Add a server"
  subtitle="Paste a subscription link or a server link."
  onclose={() => (view.panel = null)}
>
  <div class="relative">
    <!-- svelte-ignore a11y_autofocus -->
    <Textarea
      bind:value={text}
      autofocus
      spellcheck={false}
      aria-label="Links, one per line"
      placeholder="vless://… or https://…"
      class="bg-background border-border max-h-48 min-h-28 resize-none rounded-[20px] px-4 py-3 pb-12 font-mono text-xs break-all"
    />
    <Button variant="secondary" size="sm" class="absolute end-2.5 bottom-2.5" onclick={paste}>
      <HugeiconsIcon icon={ClipboardPasteIcon} />
      Paste
    </Button>
  </div>

  {#if read.items.length > 0}
    <div class="bg-primary-tint flex items-center gap-3 rounded-[20px] px-4 py-3">
      {#if only?.kind === "server"}
        <Flag flag={splitFlag(only.name).flag} />
      {:else}
        <HugeiconsIcon icon={Link04Icon} class="text-muted-foreground size-5 shrink-0" />
      {/if}
      <div class="min-w-0 flex-1">
        <div class="text-[13px]">
          {only
            ? only.kind === "server"
              ? `${protocolLabel(only.protocol)} server`
              : "Subscription"
            : summary}
        </div>
        <div class="text-muted-foreground truncate text-xs">
          {only
            ? `${only.host}${only.kind === "server" && only.port ? `, port ${only.port}` : ""}`
            : read.items.map((item) => splitFlag(item.name).name).join(", ")}
        </div>
      </div>
      <HugeiconsIcon icon={Tick02Icon} class="text-primary size-5 shrink-0" />
    </div>
  {/if}
  {#if read.unknown > 0}
    <p class="text-warning px-1 text-xs" role="status">
      {read.items.length ? `${countOf(read.unknown, "line")} skipped: not a link Zeytun knows.` : "This is not a link Zeytun knows."}
    </p>
  {/if}

  {#if only}
    <label class="block">
      <span class="mb-2.5 block text-[13px] font-medium">Name</span>
      <Input
        class={FIELD}
        value={name}
        maxlength={100}
        oninput={(event) => (typedName = { for: text, name: event.currentTarget.value })}
      />
    </label>
  {/if}
  {#if servers.length > 0 && groups.length > 0}
    <div>
      <span class="mb-2.5 block text-[13px] font-medium">Add to group</span>
      <Select.Root type="single" bind:value={group}>
        <Select.Trigger class={FIELD} aria-label="Add to group">{groupLabel}</Select.Trigger>
        <Select.Content>
          <Select.Item value="" label="Main group">Main group</Select.Item>
          {#each groups as item (item.tag)}
            <Select.Item value={item.tag} label={item.name}>{item.name}</Select.Item>
          {/each}
        </Select.Content>
      </Select.Root>
      <p class="text-muted-foreground mt-2 px-1 text-xs">The main group always has every server.</p>
    </div>
  {/if}

  {#snippet footer()}
    <Button size="lg" disabled={read.items.length === 0 || view.busy} onclick={() => void add()}>
      {#if view.busy}<Spinner class="size-4" />{/if}
      {only?.kind === "subscription" ? "Add subscription" : read.items.length > 1 ? `Add ${summary}` : "Add server"}
    </Button>
    <Button variant="secondary" size="lg" onclick={() => (view.panel = { kind: "server-new" })}>
      <HugeiconsIcon icon={PencilEdit02Icon} />
      Enter details by hand
    </Button>
  {/snippet}
</Panel>
