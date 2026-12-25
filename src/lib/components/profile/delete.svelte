<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowUp02Icon, Delete02Icon, InformationCircleIcon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import type { ProfileMeta } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";
  import { profileDialogs as dialogs } from "./dialogs.svelte";
  import Facts from "./facts.svelte";
  import Frame from "./frame.svelte";

  let { profile }: { profile: ProfileMeta } = $props();

  // svelte-ignore state_referenced_locally
  const { id, name, is_active: active } = profile;
  let deleting = $state(false);
  const counts = $derived(dialogs.counts[id]);

  async function remove() {
    if (deleting) return;
    deleting = true;
    try {
      await profileStore.deleteProfile(id);
      dialogs.close();
      appToast.success(`${name} was deleted`, {
        description: active ? `Now using ${profileStore.activeProfile?.name}, in Direct.` : undefined,
      });
    } catch (error) {
      appToast.error(error, { title: "Couldn't delete it" });
    } finally {
      deleting = false;
    }
  }
</script>

<Frame title="Delete {name}?" hint="This profile and everything in it. You can't undo this.">
  <Facts
    rows={[
      ["Servers", counts?.servers],
      ["Subscriptions", counts?.subscriptions],
      ["Rules", counts?.rules],
    ]}
  />
  <p class="text-muted-foreground flex gap-2.5 text-xs leading-4.5">
    <HugeiconsIcon icon={InformationCircleIcon} class="size-4.5 shrink-0" />
    You can export it first if you may need it again.
  </p>
  {#snippet footer()}
    <Button size="lg" variant="secondary" disabled={deleting} onclick={() => dialogs.show({ kind: "export", id })}>
      <HugeiconsIcon icon={ArrowUp02Icon} />
      Export first
    </Button>
    <Button
      size="lg"
      class="bg-destructive hover:bg-destructive/85 dark:text-background text-white"
      disabled={deleting}
      onclick={() => void remove()}
    >
      {#if deleting}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={Delete02Icon} />{/if}
      Delete profile
    </Button>
  {/snippet}
</Frame>
