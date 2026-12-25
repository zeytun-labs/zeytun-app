<script lang="ts">
  import { goto } from "$app/navigation";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon, ReloadIcon } from "@hugeicons/core-free-icons";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { Button } from "$lib/components/ui/button";
  import { platform } from "$lib/platform";
  import { insteadOfTun, nextPort } from "$lib/power";
  import { powerStore } from "$lib/stores/power.svelte";
  import { appToast } from "$lib/toast";

  const error = $derived(powerStore.error);
  const fallback = insteadOfTun(platform);

  async function attempt(action: () => Promise<unknown>) {
    try {
      await action();
      await powerStore.start();
    } catch (err) {
      appToast.error(err, { title: "Couldn't change it" });
    }
  }

  async function copyDetail(detail: string) {
    try {
      await writeText(detail);
      appToast.success("Copied");
    } catch (err) {
      appToast.error(err, { title: "Couldn't copy the error" });
    }
  }
</script>

{#snippet again(label: string)}
  <Button onclick={() => void powerStore.start()}>
    <HugeiconsIcon icon={ReloadIcon} />
    {label}
  </Button>
{/snippet}

{#if error || powerStore.stoppedByItselfAt}
  <div role="alert" class="bg-destructive-tint w-full rounded-[20px] p-4">
    <div class="flex items-center gap-2.5">
      <HugeiconsIcon icon={Alert02Icon} class="text-destructive size-4.5 shrink-0" />
      <h2 class="text-sm font-medium">
        {#if error?.kind === "port"}
          Another app is using port {error.port}
        {:else if error?.kind === "permission"}
          {powerStore.mode === "tun" ? "TUN needs permission" : "Zeytun needs permission"}
        {:else if error}
          Something went wrong
        {:else}
          Zeytun stopped by itself
        {/if}
      </h2>
    </div>
    <p class="text-muted-foreground mt-2 text-[13px] leading-[18px]">
      {#if error?.kind === "port"}
        Close that app, or let Zeytun use another port.
      {:else if error?.kind === "permission"}
        {platform === "windows" ? "Windows" : "The system"} did not give Zeytun permission.
        {powerStore.mode === "tun"
          ? `Allow it, or use ${fallback.title}, which does not need it.`
          : "Allow it and try again."}
      {:else if error}
        <span class="line-clamp-3 break-words select-text" title={error.detail}>{error.detail}</span>
      {:else}
        Your apps are using the internet directly now. Your rules and servers are safe.
      {/if}
    </p>
    <div class="mt-3 flex flex-wrap gap-2">
      {#if error?.kind === "port"}
        {@const port = nextPort(error.port)}
        <Button onclick={() => attempt(() => powerStore.setPort(port))}>Use {port}</Button>
        <Button variant="secondary" onclick={() => void powerStore.start()}>Try again</Button>
      {:else if error?.kind === "permission"}
        {@render again("Try again")}
        {#if powerStore.mode === "tun"}
          <Button
            variant="secondary"
            onclick={() => attempt(() => powerStore.setMode(fallback.mode))}
          >
            Use {fallback.title}
          </Button>
        {/if}
      {:else if error}
        {@const detail = error.detail}
        {@render again("Try again")}
        <Button variant="secondary" onclick={() => copyDetail(detail)}>Copy error</Button>
      {:else}
        {@render again("Turn on again")}
        <Button variant="secondary" onclick={() => void goto("/logs")}>See logs</Button>
      {/if}
    </div>
  </div>
{/if}
