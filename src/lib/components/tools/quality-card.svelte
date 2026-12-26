<script lang="ts">
  import { onMount } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Cancel01Icon, DashboardSpeed02Icon, ReloadIcon } from "@hugeicons/core-free-icons";
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { useCopied } from "$lib/composables/use-copied.svelte";
  import { enter } from "$lib/actions/enter";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import { placeName } from "$lib/components/rules/places";
  import Rolling from "$lib/components/rolling.svelte";
  import Pick from "$lib/components/settings/pick.svelte";
  import { Button } from "$lib/components/ui/button";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { measuring, megabits, whenText } from "$lib/core/tools";
  import { diagnosticsStore } from "$lib/stores/diagnostics.svelte";
  import { networkQualityTestStore as test } from "$lib/stores/network-quality-test.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import Facts from "./facts.svelte";
  import SpeedChart from "./speed-chart.svelte";
  import Through from "./through.svelte";

  const clip = useCopied();

  let through = $state(test.ran?.tag ?? DEFAULT_POLICY_TAG);
  let seconds = $state(String(test.ran?.seconds ?? 20) as "20" | "30" | "60");

  const progress = $derived(test.testProgress);
  const running = $derived(test.testState === "Testing");
  const failed = $derived(test.testState === "Error");
  const done = $derived(test.testState === "Completed");
  const limit = $derived(test.ran?.seconds ?? 20);
  const gone = $derived(Math.min(limit, Math.round((progress?.elapsedMs ?? 0) / 1000)));

  const now = $derived(diagnosticsStore.result);
  onMount(() => {
    if (test.testState === "Idle") void diagnosticsStore.run();
  });
  const ms = (value: number | null | undefined) =>
    value == null ? (diagnosticsStore.running ? "Checking" : "No answer") : `${value} ms`;


  function start() {
    void test.startTest({
      configUrl: settingsStore.settings.networkConfigUrl,
      outboundTag: through,
      maxRuntimeSeconds: Number(seconds),
    });
  }
</script>

{#snippet number(label: string, value: string | null, unit: string)}
  <div>
    <div class="text-muted-foreground text-[13px]">{label}</div>
    <div class="mt-1 flex items-baseline gap-2">
      <span class="text-[28px] leading-8 font-semibold tracking-tight tabular-nums"><Rolling value={value ?? "…"} /></span>
      {#if value}<span class="text-muted-foreground text-[13px]">{unit}</span>{/if}
    </div>
  </div>
{/snippet}

<HomeCard label="Connection quality" class="h-full min-h-0 flex-1 basis-0 overflow-hidden">
  <header class="shrink-0 px-6 pt-6 pb-5">
    <h1 class="text-xl leading-7 font-semibold tracking-tight">Connection quality</h1>
    <p class="text-muted-foreground mt-1 truncate text-[13px]">
      {running || done
        ? `${running ? "Testing" : "Tested"} through ${placeName(test.ran?.tag ?? through)}`
        : "Measures delay and speed through a server."}
    </p>
  </header>

  <div class="flex min-h-0 flex-1 flex-col gap-5 thin-scroll ps-6 pe-4 pb-4">
    {#if running || done}
      <div use:enter class="flex flex-wrap gap-x-10 gap-y-4">
        {@render number("Download", progress?.downloadCapacity ? megabits(progress.downloadCapacity) : null, "Mbps")}
        {@render number("Upload", progress?.uploadCapacity ? megabits(progress.uploadCapacity) : null, "Mbps")}
        {@render number("Latency", progress?.idleLatencyMs ? String(progress.idleLatencyMs) : null, "ms")}
      </div>
      <div>
        <SpeedChart samples={test.samples} seconds={limit} live={running} />
        {#if running}
          <div class="text-muted-foreground mt-2 flex justify-between text-xs tabular-nums" aria-hidden="true">
            <span>0 s</span><span>{limit / 2} s</span><span>{limit} s</span>
          </div>
        {/if}
      </div>
      {#if running}
        <div role="status">
          <div class="mb-2 flex justify-between gap-4 text-[13px]">
            <span class="font-medium">{measuring(progress)}</span>
            <span class="text-muted-foreground tabular-nums">{limit - gone} s left</span>
          </div>
          <div class="bg-muted h-2.5 overflow-hidden rounded-[4px]">
            <div
              class="bg-primary h-full rounded-[4px] transition-[width] duration-700 ease-linear motion-reduce:transition-none"
              style:width="{(gone / limit) * 100}%"
            ></div>
          </div>
        </div>
      {:else}
        <div use:enter><Facts
          items={[
            { label: "Response while downloading", value: `${progress?.downloadRpm ?? 0} round trips a minute` },
            { label: "Response while uploading", value: `${progress?.uploadRpm ?? 0} round trips a minute` },
            { label: "Tested", value: `${whenText(test.finishedAt ?? Date.now())}, ${gone} seconds` },
          ]}
        /></div>
      {/if}
    {:else}
      {#if failed}
        <div role="alert" class="bg-destructive-tint rounded-[20px] px-4 py-3.5">
          <h2 class="text-sm font-medium">The test did not finish</h2>
          <p class="text-muted-foreground mt-1 text-xs leading-4.5 break-words select-text">
            {progress?.error || "Try again in a moment."}
          </p>
        </div>
      {/if}
      <section>
        <div class="mb-2 flex h-8 items-center justify-between">
          <h2 class="text-[13px] font-medium">Right now</h2>
          <div class="-me-2 flex">
            <Button variant="ghost" size="sm" class="text-xs" disabled={!now?.report} onclick={() => now?.report && void clip.copy(now.report)}>
              <CopyMark copied={clip.copied} label="Copy details" iconClass="size-3.5" />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Check again"
              title="Check again"
              disabled={diagnosticsStore.running}
              onclick={() => void diagnosticsStore.run()}
            >
              <HugeiconsIcon icon={ReloadIcon} class={diagnosticsStore.running ? "motion-safe:animate-spin" : ""} />
            </Button>
          </div>
        </div>
        <Facts
          items={[
            { label: "Your router", value: ms(now?.routerMs) },
            { label: "Finding a website (DNS)", value: ms(now?.dnsMs) },
            { label: "Internet, direct", value: ms(now?.directMs) },
            {
              label: "Internet, through the server",
              value: now && !now.proxyTested ? "Zeytun is off" : ms(now?.proxyMs),
            },
          ]}
        />
      </section>
    {/if}
  </div>

  <footer class="flex shrink-0 flex-col gap-6 px-6 pt-3 pb-6">
    {#if running}
      <Button variant="secondary" size="lg" onclick={() => void test.cancelTest()}>
        <HugeiconsIcon icon={Cancel01Icon} />
        Stop
      </Button>
    {:else}
      <div class="grid grid-cols-2 gap-3">
        <div class="min-w-0">
          <span class="mb-2.5 block text-[13px] font-medium">Test through</span>
          <Through bind:value={through} />
        </div>
        <div class="min-w-0">
          <span class="mb-2.5 block text-[13px] font-medium">For</span>
          <Pick
            label="How long"
            class="w-full"
            value={seconds}
            options={[
              { value: "20", label: "20 seconds" },
              { value: "30", label: "30 seconds" },
              { value: "60", label: "60 seconds" },
            ]}
            onpick={(next) => (seconds = next)}
          />
        </div>
      </div>
      <Button size="lg" disabled={!profileStore.isRunning} onclick={start}>
        {#if done || failed}<HugeiconsIcon icon={ReloadIcon} />{:else}<HugeiconsIcon icon={DashboardSpeed02Icon} />{/if}
        {!profileStore.isRunning ? "Turn Zeytun on to test" : done || failed ? "Test again" : "Start test"}
      </Button>
    {/if}
  </footer>
</HomeCard>
