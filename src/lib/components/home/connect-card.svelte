<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Rotate02Icon, SystemUpdate01Icon } from "@hugeicons/core-free-icons";
  import { prefersReducedMotion } from "svelte/motion";
  import { enter } from "$lib/actions/enter";
  import { coreRestart } from "$lib/core/api";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { formatRunning } from "$lib/power";
  import { powerStore } from "$lib/stores/power.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { updaterStore } from "$lib/stores/updater.svelte";
  import { appToast } from "$lib/toast";
  import Flurry from "$lib/components/pet/flurry.svelte";
  import Perch from "$lib/components/pet/perch.svelte";
  import { winterNow } from "$lib/components/pet/season.svelte";
  import CoverPicker from "./cover-picker.svelte";
  import HomeCard from "./home-card.svelte";
  import PowerButton from "./power-button.svelte";
  import ProblemBox from "./problem-box.svelte";

  let now = $state(Date.now());
  $effect(() => {
    if (powerStore.phase !== "on") return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 15_000);
    return () => clearInterval(timer);
  });

  /** Nothing to turn on yet; the other side of Home shows how to begin. */
  const empty = $derived(powerStore.phase === "off" && profileStore.hasNoServers);

  const title = $derived(
    { off: empty ? "No servers yet" : "Off", starting: "Turning on", on: "On", stopping: "Turning off" }[
      powerStore.phase
    ],
  );

  const modeName = $derived(
    { tun: "TUN", "system-proxy": "System Proxy", "proxy-only": "the proxy" }[
      powerStore.mode
    ],
  );

  const line = $derived.by(() => {
    switch (powerStore.phase) {
      case "starting":
        return `Starting ${modeName}…`;
      case "stopping":
        return `Stopping ${modeName}…`;
      case "on":
        if (powerStore.mode === "proxy-only")
          return "Only apps set to the address below use Zeytun";
        return `Running for ${formatRunning(now - (powerStore.startedAt ?? now))}`;
      default:
        if (powerStore.error) return "Could not turn on";
        if (powerStore.stoppedByItselfAt)
          return `Stopped at ${powerStore.stoppedByItselfAt.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}`;
        if (empty) return "Add one to turn Zeytun on";
        return "Your traffic is not going through Zeytun";
    }
  });

  const problem = $derived(
    powerStore.phase === "off" &&
      (powerStore.error !== null || powerStore.stoppedByItselfAt !== null),
  );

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

<HomeCard label="Power" class="relative isolate h-full min-h-0 overflow-y-auto p-6 [scrollbar-width:none]">
  {#if winterNow.on && !prefersReducedMotion.current}
    <Flurry />
  {/if}
  <div class="flex shrink-0 flex-wrap justify-center gap-2">
    {#if profileStore.pendingRestart && powerStore.phase === "on"}
      <Button size="sm" variant="secondary" disabled={restarting} onclick={restart}>
        {#if restarting}
          <Spinner class="size-4" />
        {:else}
          <HugeiconsIcon icon={Rotate02Icon} />
        {/if}
        Restart to apply changes
      </Button>
    {/if}
    {#if updaterStore.ready}
      <Button size="sm" variant="secondary" onclick={() => void updaterStore.install()}>
        <HugeiconsIcon icon={SystemUpdate01Icon} />
        Update Zeytun
      </Button>
    {/if}
  </div>

  <div class="flex flex-1 flex-col items-center justify-center py-3">
    <PowerButton compact={problem} disabled={empty} />
    <div class="mt-5 text-center" aria-live="polite" use:enter={{ key: title, y: 6 }}>
      <h1 class="text-[28px] leading-9 font-semibold tracking-tight">{title}</h1>
      <p class="text-muted-foreground mt-1 text-[13px]">{line}</p>
    </div>
  </div>

  <div class="relative flex shrink-0 flex-col gap-5">
    <Perch />
    {#if problem}
      <ProblemBox />
    {/if}
    <CoverPicker />
  </div>
</HomeCard>
