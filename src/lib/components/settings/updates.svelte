<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { RefreshIcon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import { monthText, releaseHighlights, versionText } from "$lib/about";
  import { geoipStore } from "$lib/stores/geoip.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { updaterStore } from "$lib/stores/updater.svelte";
  import { changeSetting } from "./change";
  import Row from "./row.svelte";
  import Section from "./section.svelte";

  let version = $state("");
  const have = $derived(version ? `You have ${versionText(version)}.` : "");
  const phase = $derived(updaterStore.phase);
  const update = $derived(updaterStore.update);
  const next = $derived(update ? versionText(update.version) : "");
  const percent = $derived(Math.round(updaterStore.progress * 100));
  const news = $derived(update ? releaseHighlights(update.notes) : []);

  onMount(() => {
    getVersion().then(
      (value) => (version = value ?? ""),
      (error) => console.error("Failed to read the version", error),
    );
    void geoipStore.loadMonth();
  });
</script>

<Section title="Zeytun">
  {#if update && phase === "ready"}
    <Row title="{next} is ready" hint="{have} Zeytun restarts to install it.">
      <Button onclick={() => void updaterStore.install()}>Install now</Button>
    </Row>
  {:else if update && phase === "downloading"}
    <Row title="Downloading {next}" hint={have}>
      <div class="flex w-50 shrink-0 items-center gap-3">
        <div
          class="bg-muted h-1.5 flex-1 overflow-hidden rounded-full"
          role="progressbar"
          aria-label="Downloading {next}"
          aria-valuemin="0"
          aria-valuemax="100"
          aria-valuenow={percent}
        >
          <div class="bg-primary h-full rounded-full transition-[width] duration-200" style="width: {percent}%"></div>
        </div>
        <span class="w-9 text-end text-xs tabular-nums">{percent}%</span>
      </div>
    </Row>
  {:else if update}
    <Row title="{next} is available" hint={have}>
      <Button onclick={() => void updaterStore.download()}>Download</Button>
    </Row>
  {:else}
    <Row title={updaterStore.upToDate ? "Zeytun is up to date" : "Check for a new version"} hint={have}>
      <Button variant="secondary" disabled={phase === "checking"} onclick={() => void updaterStore.check()}>
        {#if phase === "checking"}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={RefreshIcon} />{/if}
        {phase === "checking" ? "Checking" : "Check"}
      </Button>
    </Row>
  {/if}
  <Row label title="Get early versions" hint="They come sooner and may have problems.">
    <Switch
      checked={settingsStore.settings.receivePrereleaseUpdates}
      disabled={phase === "checking" || phase === "downloading" || phase === "ready"}
      onCheckedChange={(on: boolean) => {
        void changeSetting("receivePrereleaseUpdates", on);
        void updaterStore.check();
      }}
    />
  </Row>
  {#if news.length > 0}
    <div class="bg-background border-border rounded-[20px] border px-4.5 py-4 text-[13px]">
      <h3 class="font-medium">What's new</h3>
      <ul class="text-muted-foreground mt-2.5 flex flex-col gap-2">
        {#each news as line, index (index)}<li class="select-text">{line}</li>{/each}
      </ul>
    </div>
  {/if}
</Section>

<Section title="Country database">
  <Row label title="Update on its own" hint="Zeytun looks for a new one every time it opens.">
    <Switch
      checked={settingsStore.settings.autoUpdateGeoIp}
      onCheckedChange={(on: boolean) => void changeSetting("autoUpdateGeoIp", on)}
    />
  </Row>
  <Row title="Check now" hint={geoipStore.month ? `You have ${monthText(geoipStore.month)}.` : undefined}>
    <Button variant="secondary" disabled={geoipStore.updating} onclick={() => void geoipStore.check()}>
      {#if geoipStore.updating}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={RefreshIcon} />{/if}
      {geoipStore.updating ? "Checking" : "Check"}
    </Button>
  </Row>
</Section>
