<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { InformationCircleIcon, ViewIcon, ViewOffIcon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import * as Select from "$lib/components/ui/select";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import { countOf, everyText, readPasted } from "$lib/core/server-view";
  import type { SubscriptionSource } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { FIELD } from "./look";
  import Panel from "./panel.svelte";
  import { serversView as view } from "./view.svelte";

  let { source = null, initialUrl = "" }: { source?: SubscriptionSource | null; initialUrl?: string } =
    $props();

  // The page makes a new form for every subscription, so these are read once.
  // svelte-ignore state_referenced_locally
  const settings = source?.settings;
  // svelte-ignore state_referenced_locally
  let url = $state(settings?.url ?? initialUrl);
  let typedName = $state<string | null>(settings?.name ?? null);
  let autoUpdate = $state(settings?.auto_update ?? true);
  let hours = $state(settings?.update_interval_hours ?? 24);
  let showUrl = $state(!settings);

  const read = $derived(readPasted(url).items[0]);
  const validUrl = $derived(read?.kind === "subscription");
  const name = $derived(typedName ?? (read?.kind === "subscription" ? read.name : ""));

  const HOURS = [1, 6, 12, 24, 72, 168];
  const hourOptions = $derived(
    [...new Set([...HOURS, hours])].sort((a, b) => a - b),
  );

  async function save() {
    let id = source?.id ?? "";
    const saved = await view.run("Couldn't save the subscription", async () => {
      const next = {
        name: name.trim(),
        url: url.trim(),
        enabled: settings?.enabled ?? true,
        auto_update: autoUpdate,
        update_interval_hours: hours,
      };
      if (source) await subscriptionsStore.update(source.id, next);
      else id = (await subscriptionsStore.create(next)).id;
    });
    if (!saved) return;
    view.panel = { kind: "subscription", id };
    const current = subscriptionsStore.sources.find((item) => item.id === id);
    // A new link may lead to other servers, so fetch them at once.
    if (current && url.trim() !== settings?.url) void view.updateSubscription(current);
  }
</script>

<Panel
  title={source ? `Edit ${source.settings.name}` : "Add a subscription"}
  subtitle={source
    ? countOf(profileStore.proxies.filter((p) => p.source_id === source.id).length, "server")
    : "Paste the link from your provider."}
  onclose={() => (view.panel = source ? { kind: "subscription", id: source.id } : null)}
>
  <form
    id="subscription-form"
    class="flex flex-col gap-5"
    onsubmit={(event) => {
      event.preventDefault();
      if (validUrl && name.trim()) void save();
    }}
  >
    <div class="flex flex-col gap-5 {source ? 'flex-col-reverse' : ''}">
      <div>
        <label for="subscription-url" class="mb-2.5 block text-[13px] font-medium">Link</label>
        <div class="relative">
          <!-- svelte-ignore a11y_autofocus -->
          <Input
            id="subscription-url"
            bind:value={url}
            type={showUrl ? "text" : "password"}
            autocomplete="off"
            spellcheck={false}
            autofocus={!source}
            placeholder="https://…"
            class="{FIELD} pe-10 font-mono text-xs!"
          />
          <Button
            variant="ghost"
            size="icon-sm"
            class="absolute end-1 top-0.75"
            aria-label={showUrl ? "Hide the link" : "Show the link"}
            onclick={() => (showUrl = !showUrl)}
          >
            <HugeiconsIcon icon={showUrl ? ViewOffIcon : ViewIcon} />
          </Button>
        </div>
        {#if url.trim() && !validUrl}
          <p class="text-destructive mt-2 px-1 text-xs">The link must start with https:// or http://</p>
        {/if}
      </div>
      <label class="block">
        <span class="mb-2.5 block text-[13px] font-medium">Name</span>
        <Input
          value={name}
          maxlength={100}
          oninput={(event) => (typedName = event.currentTarget.value)}
          class={FIELD}
          placeholder="Personal"
        />
      </label>
    </div>

    <div class="flex items-center justify-between gap-4">
      <div>
        <div id="form-auto-update" class="text-[13px] font-medium">Update on its own</div>
        <div class="text-muted-foreground text-xs">Keeps the servers fresh</div>
      </div>
      <Switch aria-labelledby="form-auto-update" bind:checked={autoUpdate} />
    </div>
    {#if autoUpdate}
      <div>
        <span class="mb-2.5 block text-[13px] font-medium">How often</span>
        <Select.Root type="single" value={String(hours)} onValueChange={(v) => v && (hours = Number(v))}>
          <Select.Trigger class={FIELD} aria-label="How often">{everyText(hours)}</Select.Trigger>
          <Select.Content>
            {#each hourOptions as option (option)}
              <Select.Item value={String(option)} label={everyText(option)}>{everyText(option)}</Select.Item>
            {/each}
          </Select.Content>
        </Select.Root>
      </div>
    {/if}
  </form>

  <p class="text-muted-foreground flex gap-2.5 px-1 text-xs leading-4.5">
    <HugeiconsIcon icon={InformationCircleIcon} class="size-4.5 shrink-0" />
    The link is private, like a password. Share it only with people you trust.
  </p>

  {#snippet footer()}
    <Button size="lg" type="submit" form="subscription-form" disabled={!validUrl || !name.trim() || view.busy}>
      {#if view.busy}<Spinner class="size-4" />{/if}
      {source ? "Save" : "Add subscription"}
    </Button>
  {/snippet}
</Panel>
