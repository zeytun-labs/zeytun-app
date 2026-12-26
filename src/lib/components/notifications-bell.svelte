<script lang="ts">
  import { goto } from "$app/navigation";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Alert02Icon,
    Cancel01Icon,
    InformationCircleIcon,
    Notification03Icon,
    Rotate02Icon,
    Tick02Icon,
  } from "@hugeicons/core-free-icons";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { rulesView } from "$lib/components/rules/view.svelte";
  import { serversView } from "$lib/components/servers/view.svelte";
  import { Button } from "$lib/components/ui/button";
  import * as Popover from "$lib/components/ui/popover";
  import { Spinner } from "$lib/components/ui/spinner";
  import { usageView } from "$lib/components/usage/view.svelte";
  import { coreRestart, crashDumpRead } from "$lib/core/api";
  import { noticeOf, shortAgo, type Notice } from "$lib/core/notices";
  import { setName } from "$lib/core/rules";
  import { notificationStore, type CoreNotification } from "$lib/stores/notifications.svelte";
  import { powerStore } from "$lib/stores/power.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { updaterStore } from "$lib/stores/updater.svelte";
  import { appToast } from "$lib/toast";

  let { class: className }: { class?: string } = $props();

  let open = $state(false);
  let now = $state(Date.now());
  let busy = $state<string | null>(null);
  /** The menu around the button grows under the pointer; the bell itself stays put. */
  let bell = $state<HTMLElement | null>(null);

  const unread = $derived(notificationStore.unreadCount);
  const items = $derived(notificationStore.visibleItems);
  const restartWaits = $derived(profileStore.pendingRestart && profileStore.isRunning);

  const sourceOf = (id?: string) => subscriptionsStore.sources.find((source) => source.id === id);
  const setOf = (tag?: string) => rulesView.sets.find((set) => set.tag === tag);
  const names = {
    subscription: (id: string) => sourceOf(id)?.settings.name,
    set: (tag: string) => {
      const set = setOf(tag);
      return set && setName(set);
    },
  };

  /** Only offer what can still be done. */
  function stillPossible(item: CoreNotification, { action }: Notice): boolean {
    switch (action?.does) {
      case "update-subscription":
        return !!sourceOf(item.attrs.source_id);
      case "download-sets":
        return !!setOf(item.attrs.tag) && notificationStore.rulesetStatus(item.attrs.tag) !== "ready";
      case "turn-on":
        return powerStore.phase === "off";
      case "download-update":
        return updaterStore.phase === "available";
      case "install-update":
        return updaterStore.ready;
      case undefined:
        return false;
      default:
        return true;
    }
  }

  async function act(item: CoreNotification, does: NonNullable<Notice["action"]>["does"]) {
    switch (does) {
      case "update-subscription": {
        const source = sourceOf(item.attrs.source_id);
        if (source) await serversView.updateSubscription(source);
        return;
      }
      case "download-sets":
        await rulesView.retrySets(setOf(item.attrs.tag)?.download_policy || "direct");
        return;
      case "turn-on":
        open = false;
        await powerStore.start();
        if (powerStore.isOn) notificationStore.dismissCritical(item.id);
        else void goto("/");
        return;
      case "download-update":
        open = false;
        void goto("/settings?tab=updates");
        await updaterStore.download();
        return;
      case "install-update":
        await updaterStore.install();
        return;
      case "copy-crash":
        // The button itself turns into "Copied"; no toast.
        await writeText(await crashDumpRead(item.attrs.path));
        copiedId = item.id;
        clearTimeout(copiedTimer);
        copiedTimer = setTimeout(() => (copiedId = null), 1600);
        return;
      case "see-wrapped":
        open = false;
        usageView.openReport({ kind: "wrapped", period: JSON.parse(item.attrs.period) });
        void goto("/usage");
    }
  }

  /** Notification whose "Copy report" just worked. */
  let copiedId = $state<string | null>(null);
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;

  async function run(id: string, title: string, action: () => Promise<unknown>) {
    if (busy) return;
    busy = id;
    try {
      await action();
    } catch (error) {
      appToast.error(error, { title });
    } finally {
      busy = null;
    }
  }

  function restart() {
    void run("restart", "Couldn't restart", async () => {
      await coreRestart();
      await profileStore.refresh();
    });
  }

  function onOpenChange(next: boolean) {
    // Read once seen: the new ones stay marked for as long as the list is open.
    if (!next) return notificationStore.markAllRead();
    now = Date.now();
    if (subscriptionsStore.activeProfileId !== profileStore.activeProfileId) void subscriptionsStore.load();
  }
</script>

{#snippet button(id: string, label: string, main: boolean, onclick: () => void, copies = false)}
  <Button
    size="sm"
    variant={main ? "default" : "secondary"}
    class="mt-2.5 h-7 px-3 text-xs {main ? '' : 'bg-foreground/10 hover:bg-foreground/15'}"
    disabled={busy !== null}
    {onclick}
  >
    {#if copies}
      <CopyMark copied={copiedId === id} {label} iconClass="size-3.5" />
    {:else}
      {#if busy === id}<Spinner class="size-3.5" />{/if}
      {label}
    {/if}
  </Button>
{/snippet}

<Popover.Root bind:open {onOpenChange}>
  <Popover.Trigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        class={className}
        aria-label={unread > 0 ? `Notifications, ${unread} new` : "Notifications"}
        data-nav
      >
        <span bind:this={bell} class="relative flex size-9 shrink-0 items-center justify-center">
          <HugeiconsIcon icon={Notification03Icon} class="size-5!" />
          {#if unread > 0}
            <span
              class="bg-destructive dark:text-background absolute end-0 top-0 flex h-4 min-w-4 items-center justify-center rounded-full px-1 text-[10px] font-medium text-white"
              aria-hidden="true"
            >
              {unread > 9 ? "9+" : unread}
            </span>
          {/if}
        </span>
        <span class="truncate pr-2.5 opacity-0 transition-opacity duration-200 group-hover/pill:opacity-100">
          Notifications
        </span>
      </button>
    {/snippet}
  </Popover.Trigger>
  <Popover.Content
    class="bg-card border-border max-h-[min(35rem,calc(100vh-2.5rem))] w-95 gap-0 rounded-[28px] border p-3 ring-0"
    side="right"
    align="end"
    sideOffset={24}
    customAnchor={bell}
    collisionPadding={20}
    aria-label="Notifications"
  >
    <header class="flex h-10 shrink-0 items-center justify-between ps-3">
      <h2 class="text-[15px] font-semibold">Notifications</h2>
      {#if items.length > 0}
        <Button variant="ghost" size="sm" onclick={() => notificationStore.clear()}>Clear all</Button>
      {/if}
    </header>

    <div class="thin-scroll -me-2 flex min-h-0 flex-1 flex-col gap-1">
      {#if restartWaits || busy === "restart"}
        <div class="bg-muted flex shrink-0 gap-3 rounded-[20px] p-3">
          <HugeiconsIcon icon={Rotate02Icon} class="text-warning size-5 shrink-0" />
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-medium">Restart to use your changes</div>
            <p class="text-muted-foreground mt-0.5 text-xs">Your connection drops for a moment.</p>
            {@render button("restart", "Restart", true, restart)}
          </div>
        </div>
      {/if}

      {#each items as item (item.id)}
        {@const notice = noticeOf(item, names)}
        <div class="group/notice flex shrink-0 gap-3 rounded-[20px] p-3 {item.read ? '' : 'bg-muted'}">
          {#if notice.tone === "problem"}
            <HugeiconsIcon icon={Alert02Icon} class="{item.severity >= 3 ? 'text-destructive' : 'text-warning'} size-5 shrink-0" />
          {:else if notice.tone === "good"}
            <HugeiconsIcon icon={Tick02Icon} class="text-primary size-5 shrink-0" />
          {:else}
            <HugeiconsIcon icon={InformationCircleIcon} class="text-muted-foreground size-5 shrink-0" />
          {/if}
          <div class="min-w-0 flex-1">
            <div class="flex items-start justify-between gap-3">
              {#if notice.page}
                <a
                  href={notice.page}
                  onclick={() => (open = false)}
                  class="focus-visible:ring-ring rounded text-[13px] leading-5 font-medium break-words outline-none hover:underline focus-visible:ring-2"
                >{notice.title}</a>
              {:else}
                <div class="text-[13px] leading-5 font-medium break-words">{notice.title}</div>
              {/if}
              <!-- The time makes room for the cross, in the same place. -->
              <div class="relative flex h-5 shrink-0 items-center">
                <span class="text-muted-foreground text-xs group-focus-within/notice:opacity-0 group-hover/notice:opacity-0">
                  {shortAgo(item.ts_ms, now)}
                </span>
                <button
                  type="button"
                  aria-label="Remove"
                  title="Remove"
                  onclick={() => notificationStore.deleteItem(item.id)}
                  class="hover:bg-foreground/10 focus-visible:ring-ring text-muted-foreground absolute -end-1 flex size-6 items-center justify-center rounded-full opacity-0 outline-none group-hover/notice:opacity-100 focus-visible:opacity-100 focus-visible:ring-2"
                >
                  <HugeiconsIcon icon={Cancel01Icon} class="size-3.5" />
                </button>
              </div>
            </div>
            {#if notice.text}
              <p class="text-muted-foreground mt-0.5 line-clamp-3 text-xs leading-4.5 break-words select-text" title={notice.text}>
                {notice.text}
              </p>
            {/if}
            {#if notice.action && stillPossible(item, notice)}
              {@const action = notice.action}
              {@render button(item.id, action.label, notice.tone === "problem", () =>
                void run(item.id, "Couldn't do that", () => act(item, action.does)), action.does === "copy-crash")}
            {/if}
          </div>
        </div>
      {:else}
        {#if !restartWaits && busy !== "restart"}
          <div class="flex flex-col items-center gap-3 px-6 pt-8 pb-10 text-center">
            <span class="bg-muted flex size-12 items-center justify-center rounded-2xl">
              <HugeiconsIcon icon={Notification03Icon} class="text-muted-foreground size-5.5" />
            </span>
            <div>
              <div class="text-sm font-medium">Nothing new</div>
              <p class="text-muted-foreground mt-1 text-[13px]">Zeytun tells you here when something needs you.</p>
            </div>
          </div>
        {/if}
      {/each}
    </div>
  </Popover.Content>
</Popover.Root>
