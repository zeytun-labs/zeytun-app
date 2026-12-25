<script lang="ts">
  // For pages without the top bar: saved changes wait for a restart.
  import { slide } from "svelte/transition";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Rotate02Icon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { coreRestart } from "$lib/core/api";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";

  let restarting = $state(false);
  async function restart() {
    if (restarting) return;
    restarting = true;
    try {
      await coreRestart();
      await profileStore.refresh();
    } catch (error) {
      appToast.error(error, { title: "Couldn't restart" });
    } finally {
      restarting = false;
    }
  }
</script>

{#if restarting || (profileStore.pendingRestart && profileStore.isRunning)}
  <div
    transition:slide={{ duration: 180 }}
    class="border-border flex shrink-0 items-center justify-between gap-4 border-t py-3 ps-6 pe-4"
    role="status"
  >
    <span class="text-[13px]">Saved. Restart to use your changes.</span>
    <Button size="sm" disabled={restarting} onclick={() => void restart()}>
      {#if restarting}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={Rotate02Icon} />{/if}
      {restarting ? "Restarting" : "Restart"}
    </Button>
  </div>
{/if}
