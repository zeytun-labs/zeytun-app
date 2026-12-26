<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowDown02Icon, Cancel01Icon, File01Icon, InformationCircleIcon } from "@hugeicons/core-free-icons";
  import { FIELD } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import { coreProfileImportConfirm, coreProfileImportPreview } from "$lib/core/api";
  import type { ImportPreview } from "$lib/core/types";
  import { errorMessage } from "$lib/errors";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";
  import { profileDialogs as dialogs, switchTo } from "./dialogs.svelte";
  import Facts from "./facts.svelte";
  import Frame from "./frame.svelte";

  const MAX_BYTES = 32 * 1024 * 1024;

  let input = $state<HTMLInputElement | null>(null);
  let file = $state.raw<{ name: string; text: string; preview: ImportPreview } | null>(null);
  let name = $state("");
  let problem = $state<string | null>(null);
  let busy = $state(false);
  let over = $state(false);

  async function read(picked: File | undefined) {
    if (!picked || busy) return;
    problem = null;
    if (picked.size > MAX_BYTES) {
      problem = "This file is too big to be a profile.";
      return;
    }
    busy = true;
    try {
      const text = await picked.text();
      const preview = await coreProfileImportPreview(text);
      file = { name: picked.name, text, preview };
      name = preview.name;
    } catch (error) {
      console.error("Not a profile file:", error);
      problem = `Zeytun can't read ${picked.name}. ${errorMessage(error)}`;
    } finally {
      busy = false;
    }
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (!file || busy) return;
    busy = true;
    try {
      const created = await coreProfileImportConfirm(file.text, file.preview.preview_token, name.trim() || null);
      await profileStore.refresh();
      dialogs.close();
      appToast.success(`${created.name} was imported`, {
        duration: 10_000,
        action: { label: "Switch to it", onClick: () => void switchTo(created.id) },
      });
    } catch (error) {
      appToast.error(error, { title: "Couldn't import it" });
    } finally {
      busy = false;
    }
  }
</script>

<form onsubmit={add} class="flex min-h-0 flex-col">
  <Frame title="Import a profile" hint="From a .zeytun.json file.">
    {#if file}
      <div class="bg-primary-tint flex items-center gap-3 rounded-[20px] p-3">
        <span class="bg-muted flex size-9 shrink-0 items-center justify-center rounded-xl">
          <HugeiconsIcon icon={File01Icon} class="text-muted-foreground size-4.5" />
        </span>
        <div class="min-w-0 flex-1">
          <div class="truncate text-[13px] font-medium" title={file.name}>{file.name}</div>
          <div class="text-muted-foreground text-xs">Ready to import</div>
        </div>
        <Button variant="ghost" size="icon-sm" aria-label="Pick another file" onclick={() => (file = null)}>
          <HugeiconsIcon icon={Cancel01Icon} />
        </Button>
      </div>
      <label class="block">
        <span class="mb-2.5 block text-[13px] font-medium">Name</span>
        <Input class="{FIELD} text-[13px]!" bind:value={name} maxlength={100} placeholder={file.preview.name} />
      </label>
      <Facts
        rows={[
          ["Subscriptions", file.preview.source_count],
          ["Servers", file.preview.proxy_count],
          ["Groups", file.preview.policy_count],
          ["Rules", file.preview.rule_count],
        ]}
      />
      <p class="text-muted-foreground flex gap-2.5 text-xs leading-4.5">
        <HugeiconsIcon icon={InformationCircleIcon} class="size-4.5 shrink-0" />
        It is added as a new profile. {profileStore.activeProfile?.name ?? "The one you use"} stays as it is.
      </p>
    {:else}
      <input
        bind:this={input}
        type="file"
        accept=".json"
        class="hidden"
        onchange={(event) => {
          void read(event.currentTarget.files?.[0]);
          // The same file can be picked again after a problem.
          event.currentTarget.value = "";
        }}
      />
      <button
        type="button"
        disabled={busy}
        onclick={() => input?.click()}
        ondragover={(event) => {
          event.preventDefault();
          over = true;
        }}
        ondragleave={() => (over = false)}
        ondrop={(event) => {
          event.preventDefault();
          over = false;
          void read(event.dataTransfer?.files[0]);
        }}
        class="focus-visible:ring-ring flex flex-col items-center gap-3 rounded-[20px] border-[1.5px] border-dashed px-6 py-9 text-center outline-none focus-visible:ring-2 {over
          ? 'border-primary bg-primary-tint'
          : 'border-chart-4 hover:bg-muted/60'}"
      >
        <span class="bg-muted flex size-12 items-center justify-center rounded-2xl">
          {#if busy}
            <Spinner class="text-primary size-5" />
          {:else}
            <HugeiconsIcon icon={File01Icon} class="text-muted-foreground size-5.5" />
          {/if}
        </span>
        <span>
          <span class="block text-sm font-medium">Choose a file</span>
          <span class="text-muted-foreground mt-1 block text-[13px]">Export a profile on the other computer to get one.</span>
        </span>
      </button>
      {#if problem}
        <p role="alert" class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-xs leading-4.5 break-words select-text">{problem}</p>
      {/if}
    {/if}

    {#snippet footer()}
      <Button type="submit" size="lg" disabled={!file || busy}>
        {#if busy && file}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={ArrowDown02Icon} />{/if}
        Import
      </Button>
    {/snippet}
  </Frame>
</form>
