<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Alert02Icon,
    Cancel01Icon,
    DashboardSpeed02Icon,
    GameController03Icon,
    InformationCircleIcon,
    ReloadIcon,
    Tick02Icon,
  } from "@hugeicons/core-free-icons";
  import { enter } from "$lib/actions/enter";
  import HomeCard from "$lib/components/home/home-card.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { callsAnswer, filteringText, mappingText, outsideAddress } from "$lib/core/tools";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { stunTestStore as test } from "$lib/stores/stun-test.svelte";
  import Facts from "./facts.svelte";
  import Through from "./through.svelte";

  let through = $state("direct");

  const running = $derived(test.testState === "Testing");
  const failed = $derived(test.testState === "Error");
  const result = $derived(test.testState === "Completed" ? test.testProgress : null);
  const answer = $derived(result && callsAnswer(result));
  const tint = $derived(
    answer?.kind === "yes" ? "bg-primary-tint" : answer?.kind === "no" ? "bg-warning/18" : "bg-muted",
  );

  const start = () => void test.startTest({ server: settingsStore.settings.stunServer, outboundTag: through });
</script>

<HomeCard label="Calls and games" class="h-full min-h-0 flex-1 basis-0 overflow-hidden">
  <header class="shrink-0 px-6 pt-6 pb-5">
    <h1 class="text-xl leading-7 font-semibold tracking-tight">Calls and games</h1>
    <p class="text-muted-foreground mt-1 text-[13px]">Checks whether other people can reach you directly.</p>
  </header>

  <div class="flex min-h-0 flex-1 flex-col gap-6 thin-scroll ps-6 pe-4 pb-4" aria-live="polite">
    {#if answer && result}
      <div use:enter class="flex items-center gap-4 rounded-[20px] px-4.5 py-4 {tint}">
        {#if answer.kind === "yes"}
          <span class="bg-primary text-primary-foreground flex size-8 shrink-0 items-center justify-center rounded-full">
            <HugeiconsIcon icon={Tick02Icon} class="size-4.5" />
          </span>
        {:else if answer.kind === "no"}
          <HugeiconsIcon icon={Alert02Icon} class="text-warning size-6 shrink-0" />
        {:else}
          <HugeiconsIcon icon={InformationCircleIcon} class="text-muted-foreground size-6 shrink-0" />
        {/if}
        <div class="min-w-0">
          <h2 class="text-[15px] leading-5 font-medium">{answer.title}</h2>
          <p class="text-muted-foreground mt-1 text-[13px] leading-4.5">{answer.text}</p>
        </div>
      </div>
      <Facts
        items={[
          { label: "Outside address", value: outsideAddress(result.externalAddr) || "Unknown" },
          { label: "Latency", value: `${result.latencyMs} ms` },
          ...(answer.kind === "unknown"
            ? []
            : [
                { label: "NAT mapping", value: mappingText(result.natMapping) },
                { label: "NAT filtering", value: filteringText(result.natFiltering) },
              ]),
          { label: "Test server", value: test.server.replace(/:\d+$/, "") },
        ]}
      />
    {:else if failed}
      <div role="alert" class="bg-destructive-tint rounded-[20px] px-4 py-3.5">
        <h2 class="text-sm font-medium">The test did not finish</h2>
        <p class="text-muted-foreground mt-1 text-xs leading-4.5 break-words select-text">
          {test.testProgress?.error || "Try again in a moment."}
        </p>
      </div>
    {:else}
      <div class="flex flex-1 flex-col items-center justify-center gap-4 py-6 text-center">
        <span class="bg-muted flex size-14 items-center justify-center rounded-2xl">
          {#if running}
            <Spinner class="text-primary size-6" />
          {:else}
            <HugeiconsIcon icon={GameController03Icon} class="text-muted-foreground size-6.5" />
          {/if}
        </span>
        <p class="text-muted-foreground max-w-64 text-[13px] leading-5">
          {running
            ? "Asking the test server how it sees you"
            : "Voice calls and games are faster when people can reach each other without a server between them."}
        </p>
      </div>
    {/if}
  </div>

  <footer class="flex shrink-0 flex-col gap-6 px-6 pt-3 pb-6">
    {#if running}
      <Button variant="secondary" size="lg" onclick={() => void test.cancelTest()}>
        <HugeiconsIcon icon={Cancel01Icon} />
        Stop
      </Button>
    {:else}
      <div>
        <span class="mb-2.5 block text-[13px] font-medium">Test through</span>
        <Through bind:value={through} />
      </div>
      <Button size="lg" disabled={!profileStore.isRunning} onclick={start}>
        {#if result || failed}<HugeiconsIcon icon={ReloadIcon} />{:else}<HugeiconsIcon icon={DashboardSpeed02Icon} />{/if}
        {!profileStore.isRunning ? "Turn Zeytun on to test" : result || failed ? "Test again" : "Start test"}
      </Button>
    {/if}
  </footer>
</HomeCard>
