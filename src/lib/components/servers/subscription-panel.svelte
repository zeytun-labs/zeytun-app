<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ArrowRight01Icon,
    Delete02Icon,
    PencilEdit02Icon,
    QrCodeIcon,
    ReloadIcon,
    Route01Icon,
  } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import { agoText, countOf, dataUsed, endDate, everyText } from "$lib/core/server-view";
  import type { SubscriptionSource } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import Panel from "./panel.svelte";
  import { serversView as view } from "./view.svelte";
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { useCopied } from "$lib/composables/use-copied.svelte";

  const clip = useCopied();

  let { source }: { source: SubscriptionSource } = $props();

  const settings = $derived(source.settings);
  const count = $derived(profileStore.proxies.filter((p) => p.source_id === source.id).length);
  const refreshing = $derived(subscriptionsStore.isRefreshing(source.id));
  const data = $derived(dataUsed(source.userinfo));
  const end = $derived(endDate(source.userinfo));
  const changes = $derived.by(() => {
    const summary = source.last_sync_summary;
    if (!summary) return null;
    const parts = [
      summary.proxies_added && `${summary.proxies_added} added`,
      summary.proxies_removed && `${summary.proxies_removed} removed`,
      summary.proxies_updated && `${summary.proxies_updated} changed`,
    ].filter(Boolean);
    return parts.join(", ") || "Nothing";
  });

  // Only the start is shown: the rest works like a password.
  const maskedLink = $derived.by(() => {
    try {
      const url = new URL(settings.url);
      const rest = `${url.pathname}${url.search}`;
      return `${url.protocol}//${url.host}${rest.slice(0, 4)}${rest.length > 4 ? "…" : ""}`;
    } catch {
      return "…";
    }
  });

  function setAutoUpdate(on: boolean) {
    void view.run("Couldn't change it", async () => {
      await subscriptionsStore.update(source.id, { ...settings, auto_update: on });
    });
  }
</script>

<Panel title={settings.name} subtitle={countOf(count, "server")}>
  {#snippet actions()}
    <Button
      variant="secondary"
      size="icon"
      aria-label="Edit {settings.name}"
      title="Edit"
      onclick={() => (view.panel = { kind: "subscription-edit", id: source.id })}
    >
      <HugeiconsIcon icon={PencilEdit02Icon} />
    </Button>
  {/snippet}

  {#if source.last_error}
    <div class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-[13px] leading-5" role="status">
      <p>The last update did not work.{count > 0 ? " Your servers are still here." : ""}</p>
      <p class="mt-1 text-xs break-words opacity-80 select-text">{source.last_error}</p>
    </div>
  {/if}

  {#if data}
    <div>
      <p class="flex items-baseline gap-2">
        <span class="text-[28px] leading-9 font-semibold tracking-tight">{data.used}</span>
        <span class="text-muted-foreground text-[13px]">
          {data.total ? `of ${data.total} used` : "used, no data limit"}
        </span>
      </p>
      {#if data.percent !== null}
        <div
          class="bg-muted mt-2 h-2.5 overflow-hidden rounded-full"
          role="progressbar"
          aria-label="Data used"
          aria-valuenow={data.percent}
          aria-valuemin={0}
          aria-valuemax={100}
        >
          <div
            class="h-full rounded-full {data.percent >= 100
              ? 'bg-destructive'
              : data.percent >= 85
                ? 'bg-warning'
                : 'bg-primary'}"
            style="width: {data.percent}%"
          ></div>
        </div>
      {/if}
    </div>
  {/if}

  <dl class="flex flex-col gap-2.5 text-[13px]">
    <div class="flex justify-between gap-6">
      <dt class="text-muted-foreground">Ends</dt>
      <dd class={end?.ended ? "text-destructive" : end && end.days < 7 ? "text-warning" : ""}>
        {!end ? "No end date" : end.ended ? `Ended ${end.date}` : `${end.date}, ${end.days < 1 ? "today" : `in ${countOf(end.days, "day")}`}`}
      </dd>
    </div>
    <div class="flex justify-between gap-6">
      <dt class="text-muted-foreground">Last update</dt>
      <dd>{agoText(source.last_success_at) ?? "Not yet"}</dd>
    </div>
    {#if changes}
      <div class="flex justify-between gap-6">
        <dt class="text-muted-foreground shrink-0">What changed</dt>
        <dd>
          <button
            type="button"
            class="focus-visible:ring-ring flex items-center gap-1.5 rounded whitespace-nowrap outline-none hover:underline focus-visible:ring-2"
            onclick={() => (view.panel = { kind: "subscription-changes", id: source.id })}
          >
            {#if source.unread_summary}
              <span class="bg-primary size-2 rounded-full" title="New"></span>
            {/if}
            {changes}
            <HugeiconsIcon icon={ArrowRight01Icon} class="text-muted-foreground size-4" />
          </button>
        </dd>
      </div>
    {/if}
  </dl>

  <div class="flex items-center justify-between gap-4">
    <div>
      <div id="auto-update" class="text-[13px] font-medium">Update on its own</div>
      <div class="text-muted-foreground text-xs">
        {settings.auto_update ? everyText(settings.update_interval_hours) : "Only when you ask"}
      </div>
    </div>
    <Switch
      aria-labelledby="auto-update"
      checked={settings.auto_update}
      disabled={view.busy}
      onCheckedChange={setAutoUpdate}
    />
  </div>

  <div>
    <h3 class="mb-2.5 text-[13px] font-medium">Link</h3>
    <div class="bg-background border-border flex h-9.5 items-center gap-1 rounded-full border ps-3.5 pe-1">
      <span class="min-w-0 flex-1 truncate font-mono text-xs">{maskedLink}</span>
      <Button variant="ghost" size="icon-sm" aria-label="Copy link" title="Copy link" onclick={() => void clip.copy(settings.url, "Couldn't copy the link")}>
        <CopyMark copied={clip.copied} label="Copy link" iconClass="" iconOnly />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Show as a code" title="Show as a code" onclick={() => (view.panel = { kind: "subscription-share", id: source.id })}>
        <HugeiconsIcon icon={QrCodeIcon} />
      </Button>
    </div>
  </div>

  <div class="flex flex-col gap-3">
    <Button variant="secondary" size="lg" disabled={refreshing} onclick={() => void view.updateSubscription(source)}>
      {#if refreshing}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={ReloadIcon} />{/if}
      {refreshing ? "Updating" : "Update now"}
    </Button>
    {#if count > 0}
      <Button
        variant="secondary"
        size="lg"
        onclick={() => {
          view.filter = source.id;
          view.open("servers");
        }}
      >
        <HugeiconsIcon icon={Route01Icon} />
        Show its {countOf(count, "server")}
      </Button>
    {/if}
  </div>

  {#snippet footer()}
    <Button
      variant="ghost"
      class="text-destructive hover:text-destructive hover:bg-destructive-tint [&_svg]:text-destructive self-start"
      onclick={() => (view.panel = { kind: "subscription-delete", id: source.id })}
    >
      <HugeiconsIcon icon={Delete02Icon} />
      Delete subscription
    </Button>
  {/snippet}
</Panel>
