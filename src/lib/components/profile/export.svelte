<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon, ArrowUp02Icon } from "@hugeicons/core-free-icons";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { coreProfileExportFile } from "$lib/core/api";
  import type { ExportMode, ProfileMeta } from "$lib/core/types";
  import { platform } from "$lib/platform";
  import { appToast } from "$lib/toast";
  import Choice from "./choice.svelte";
  import { profileDialogs as dialogs } from "./dialogs.svelte";
  import Facts from "./facts.svelte";
  import Frame from "./frame.svelte";

  let { profile }: { profile: ProfileMeta } = $props();

  let mode = $state<ExportMode>("full");
  let saving = $state(false);
  const counts = $derived(dialogs.counts[profile.id]);

  async function save() {
    if (saving) return;
    saving = true;
    try {
      const path = await coreProfileExportFile(profile.id, mode);
      dialogs.close();
      appToast.success("Saved in Downloads", {
        description: path.split(/[\\/]/).pop(),
        action: {
          label: platform === "macos" ? "Show in Finder" : "Show in folder",
          onClick: () =>
            void revealItemInDir(path).catch((error) =>
              appToast.error(error, { title: "Couldn't open the folder" }),
            ),
        },
      });
    } catch (error) {
      appToast.error(error, { title: "Couldn't save the file" });
    } finally {
      saving = false;
    }
  }
</script>

<Frame title="Export {profile.name}" hint="Saves a file to your Downloads folder.">
  <Choice
    label="What to include"
    bind:value={mode}
    options={[
      { value: "full", title: "Everything", hint: "Keeps updating on the other computer" },
      { value: "snapshot", title: "Without subscription links", hint: "Servers are saved as they are now" },
    ]}
  />
  <div class="bg-warning/15 flex gap-3 rounded-[20px] p-4">
    <HugeiconsIcon icon={Alert02Icon} class="text-warning size-4.5 shrink-0" />
    <p class="text-xs leading-4.5">
      {mode === "full"
        ? "The file has your private links and passwords, and it is not locked."
        : "The file has the passwords of your servers, and it is not locked."}
      Send it only to yourself.
    </p>
  </div>
  <Facts
    rows={[
      ["Servers", counts?.servers],
      ["Rules", counts?.rules],
    ]}
  />
  {#snippet footer()}
    <Button size="lg" disabled={saving} onclick={() => void save()}>
      {#if saving}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={ArrowUp02Icon} />{/if}
      Export
    </Button>
  {/snippet}
</Frame>
