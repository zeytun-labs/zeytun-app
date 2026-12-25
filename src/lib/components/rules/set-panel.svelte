<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Copy01Icon, Delete02Icon, PencilEdit02Icon, ReloadIcon } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import { setName } from "$lib/core/rules";
  import type { RuleSet } from "$lib/core/types";
  import { appToast } from "$lib/toast";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import GoesThrough from "./goes-through.svelte";
  import NoteField from "./note-field.svelte";
  import SetIcon from "./set-icon.svelte";
  import { setState } from "./sets";
  import ThroughSelect from "./through-select.svelte";
  import { rulesView as view } from "./view.svelte";

  let { set, live, now }: { set: RuleSet; live: Record<string, string>; now: number } = $props();

  const name = $derived(setName(set));
  const status = $derived(setState(set, now));
  const remote = $derived(set.type === "remote");
  const through = $derived(set.download_policy || "direct");
  let retryThrough = $state<string | null>(null);

  async function copy() {
    try {
      await writeText(set.source);
      appToast.success("Link copied");
    } catch (error) {
      appToast.error(error, { title: "Couldn't copy the link" });
    }
  }
</script>

<Panel title={name} subtitle={status.text}>
  {#snippet icon()}<SetIcon action={set.action} failed={status.failed} large />{/snippet}
  {#snippet actions()}
    <Switch
      checked={set.enabled !== false}
      aria-label="Use this rule set"
      onCheckedChange={(enabled) => void view.patchSet(set.id, { enabled })}
    />
  {/snippet}

  {#if status.failed}
    <div class="bg-destructive-tint rounded-[20px] p-4">
      <p class="text-destructive text-[13px] leading-5">
        The list could not be downloaded, so this rule set does nothing yet.
      </p>
      {#if status.reason}
        <p class="text-muted-foreground mt-2 text-xs leading-4.5 break-words select-text">{status.reason}</p>
      {/if}
    </div>
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Download rule sets through</h3>
      <ThroughSelect value={retryThrough ?? through} onpick={(tag) => (retryThrough = tag)} />
      <p class="text-muted-foreground mt-2 px-1 text-xs leading-4.5">
        This is used for every rule set that comes from a link. Your connection drops for a moment.
      </p>
      <Button class="mt-3 w-full" size="lg" disabled={view.busy} onclick={() => void view.retrySets(retryThrough ?? through)}>
        {#if view.busy}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={ReloadIcon} />{/if}
        Try again
      </Button>
    </div>
  {/if}

  <GoesThrough value={set.action} {live} onpick={(action) => void view.patchSet(set.id, { action })} />

  {#if remote}
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Link</h3>
      <div class="flex items-center gap-2">
        <p class="text-muted-foreground min-w-0 flex-1 truncate text-[13px] select-text" title={set.source}>
          {set.source}
        </p>
        <Button variant="ghost" size="icon-sm" aria-label="Copy link" title="Copy link" onclick={() => void copy()}>
          <HugeiconsIcon icon={Copy01Icon} />
        </Button>
      </div>
    </div>
    {#if !status.failed}
      <div>
        <h3 class="mb-2.5 text-[13px] font-medium">Download through</h3>
        <ThroughSelect value={through} onpick={(download_policy) => void view.patchSet(set.id, { download_policy })} />
        <p class="text-muted-foreground mt-2 px-1 text-xs">Zeytun looks for a newer list once a day.</p>
      </div>
    {/if}
  {/if}

  <NoteField value={set.comment ?? ""} onsave={(note) => void view.patchSet(set.id, { comment: note || null })} />

  <p class="text-muted-foreground text-xs leading-4.5">
    Rule sets are checked before your "Always on" rules. Between two of them, the upper one wins.
  </p>

  {#snippet footer()}
    <div class="flex gap-2">
      <Button variant="secondary" size="lg" class="flex-1" onclick={() => (view.panel = { kind: "edit", id: set.id })}>
        <HugeiconsIcon icon={PencilEdit02Icon} />
        Edit
      </Button>
      <Button
        variant="secondary"
        size="lg"
        class="text-destructive hover:bg-destructive-tint flex-1"
        onclick={() => void view.delete([set.id])}
      >
        <HugeiconsIcon icon={Delete02Icon} />
        Delete
      </Button>
    </div>
  {/snippet}
</Panel>
