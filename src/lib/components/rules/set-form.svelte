<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { File01Icon } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { FIELD } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import * as Tabs from "$lib/components/ui/tabs";
  import { coreStageRulesetFile } from "$lib/core/api";
  import { setName } from "$lib/core/rules";
  import type { RuleSet } from "$lib/core/types";
  import { appToast } from "$lib/toast";
  import GoesThrough from "./goes-through.svelte";
  import { rulesView as view } from "./view.svelte";

  let { set = null, live }: { set?: RuleSet | null; live: Record<string, string> } = $props();

  // The page makes a new form for every rule set, so these are read once.
  // svelte-ignore state_referenced_locally
  let type = $state<"remote" | "local">(set?.type === "local" ? "local" : "remote");
  // svelte-ignore state_referenced_locally
  let url = $state(set?.type === "remote" ? set.source : "");
  // svelte-ignore state_referenced_locally
  let typedName = $state<string | null>(set ? setName(set) : null);
  let file = $state.raw<File | null>(null);
  let input = $state<HTMLInputElement | null>(null);
  let action = $state<string | null>(null);

  const link = $derived.by(() => {
    try {
      const parsed = new URL(url.trim());
      return /^https?:$/.test(parsed.protocol) ? parsed : null;
    } catch {
      return null;
    }
  });
  const suggested = $derived(
    ((type === "local" ? file?.name : link?.pathname.split("/").pop()) ?? "").replace(/\.srs$/i, ""),
  );
  const name = $derived(typedName ?? suggested);
  const wrongFile = $derived(!!file && !/\.srs$/i.test(file.name));

  const problem = $derived.by(() => {
    if (type === "remote" && !link) return url.trim() ? "That is not a full link" : "Paste a link";
    if (type === "local" && wrongFile) return "Choose a file that ends in .srs";
    if (type === "local" && !file && set?.type !== "local") return "Choose a file";
    if (!name.trim()) return "Give it a name";
    if (!set && !action) return "Choose where it goes";
    return null;
  });

  async function save() {
    if (problem) return;
    let source = type === "remote" ? url.trim() : (set?.source ?? "");
    try {
      if (type === "local" && file) {
        source = await coreStageRulesetFile(Array.from(new Uint8Array(await file.arrayBuffer())));
      }
    } catch (error) {
      appToast.error(error, { title: "Couldn't read the file" });
      return;
    }
    const sameWay = view.sets.find((item) => item.type === "remote")?.download_policy;
    const next = {
      type,
      source,
      name: name.trim(),
      download_policy: type === "remote" ? (set?.download_policy ?? sameWay ?? "direct") : null,
    };
    if (set) {
      const { id } = set;
      if (await view.run(() => view.patchSet(id, next))) view.panel = { kind: "open", id };
    } else {
      await view.addSet({ ...next, action: action!, comment: null, enabled: true });
    }
  }
</script>

<Panel
  title={set ? `Edit ${setName(set)}` : "Add a rule set"}
  subtitle="A ready list of websites, used as one rule."
  onclose={() => (view.panel = set ? { kind: "open", id: set.id } : null)}
>
  <form
    id="set-form"
    class="flex flex-col gap-5"
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    <Tabs.Root value={type} onValueChange={(value) => (type = value as typeof type)}>
      <Tabs.List class="h-8.5! w-full" aria-label="Where the list comes from">
        <Tabs.Trigger value="remote" class="flex-1 text-xs">A link</Tabs.Trigger>
        <Tabs.Trigger value="local" class="flex-1 text-xs">A file</Tabs.Trigger>
      </Tabs.List>
    </Tabs.Root>

    {#if type === "remote"}
      <label class="block">
        <span class="mb-2.5 block text-[13px] font-medium">Link</span>
        <Input
          bind:value={url}
          class={FIELD}
          type="url"
          placeholder="https://example.com/list.srs"
          aria-invalid={url.trim() !== "" && !link}
        />
        <span class="mt-2 block px-1 text-xs {url.trim() && !link ? 'text-destructive' : 'text-muted-foreground'}">
          {url.trim() && !link ? "That is not a full link" : "The link of a sing-box list (.srs)"}
        </span>
      </label>
    {:else}
      <div>
        <span class="mb-2.5 block text-[13px] font-medium">File</span>
        <input
          bind:this={input}
          type="file"
          accept=".srs"
          class="hidden"
          onchange={(event) => (file = event.currentTarget.files?.[0] ?? file)}
        />
        <div class="bg-background border-border flex items-center gap-3 rounded-[20px] border px-4 py-3">
          <HugeiconsIcon icon={File01Icon} class="text-muted-foreground size-5 shrink-0" />
          <span class="min-w-0 flex-1 truncate text-[13px] {file || set?.type === 'local' ? '' : 'text-muted-foreground'}">
            {file?.name ?? (set?.type === "local" ? "The file you chose before" : "A sing-box list (.srs)")}
          </span>
          <Button type="button" variant="ghost" size="sm" class="-me-2" onclick={() => input?.click()}>
            {file || set?.type === "local" ? "Change" : "Choose"}
          </Button>
        </div>
        {#if wrongFile}<p class="text-destructive mt-2 px-1 text-xs">Choose a file that ends in .srs</p>{/if}
      </div>
    {/if}

    <label class="block">
      <span class="mb-2.5 block text-[13px] font-medium">Name</span>
      <Input
        class={FIELD}
        value={name}
        maxlength={100}
        placeholder="Ads"
        oninput={(event) => (typedName = event.currentTarget.value)}
      />
    </label>

    {#if !set}
      <GoesThrough value={action} {live} onpick={(tag) => (action = tag)} />
    {/if}
  </form>

  {#snippet footer()}
    <Button type="submit" form="set-form" size="lg" disabled={!!problem || view.busy} title={problem ?? undefined}>
      {#if view.busy}<Spinner class="size-4" />{/if}
      {set ? "Save" : "Add rule set"}
    </Button>
  {/snippet}
</Panel>
