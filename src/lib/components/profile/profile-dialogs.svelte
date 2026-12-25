<script lang="ts">
  import * as Dialog from "$lib/components/ui/dialog";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Delete from "./delete.svelte";
  import { profileDialogs as dialogs } from "./dialogs.svelte";
  import Export from "./export.svelte";
  import Form from "./form.svelte";
  import Import from "./import.svelte";

  // Remembered by the last one found: a deleted profile is still named while
  // its dialog fades out.
  let last = $state.raw(profileStore.activeProfile);
  const profile = $derived.by(() => {
    const { shown } = dialogs;
    if (!shown || !("id" in shown)) return null;
    return profileStore.profiles.find((item) => item.id === shown.id) ?? last;
  });
  $effect(() => {
    if (profile) last = profile;
  });
</script>

<Dialog.Root bind:open={dialogs.open}>
  <Dialog.Content
    class="bg-card border-border flex max-h-[calc(100vh-2.5rem)] flex-col gap-0 rounded-[28px] border p-0 ring-0 sm:max-w-110"
  >
    {#key dialogs.shown}
      {#if dialogs.shown?.kind === "new"}
        <Form />
      {:else if dialogs.shown?.kind === "import"}
        <Import />
      {:else if profile && dialogs.shown?.kind === "edit"}
        <Form {profile} />
      {:else if profile && dialogs.shown?.kind === "export"}
        <Export {profile} />
      {:else if profile && dialogs.shown?.kind === "delete"}
        <Delete {profile} />
      {/if}
    {/key}
  </Dialog.Content>
</Dialog.Root>
