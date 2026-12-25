<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Cancel01Icon, DashboardSpeed01Icon, RefreshIcon, Tick02Icon } from "@hugeicons/core-free-icons";
  import { FIELD } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import { coreClashProxyDelayTest, testAddress } from "$lib/core/api";
  import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { defaultSettings, settingsStore } from "$lib/stores/settings.svelte";
  import { changeSetting } from "./change";
  import Section from "./section.svelte";
  import { addressProblem, type AddressField } from "./validation";

  const FIELDS: { id: AddressField; title: string; hint: string }[] = [
    { id: "internetTestUrl", title: "Your internet", hint: "Checks that you are online without a server" },
    { id: "proxyTestUrl", title: "Servers", hint: "Measures the delay shown next to each server" },
    { id: "networkConfigUrl", title: "Connection quality", hint: "Used by the speed test in Tools" },
    { id: "stunServer", title: "Calls and games", hint: "Used by the direct connection test in Tools" },
  ];

  type Result = "testing" | { ms: number } | { problem: string };

  const saved = $derived(settingsStore.settings);
  // What is typed but not saved yet, because it can't be used.
  let typed = $state<Partial<Record<AddressField, string>>>({});
  let results = $state<Partial<Record<AddressField, Result>>>({});

  const valueOf = (id: AddressField) => typed[id] ?? saved[id];

  /** Saves what is typed. False when it can't be used. */
  function save(id: AddressField): boolean {
    const value = typed[id]?.trim();
    if (value === undefined) return true;
    const problem = addressProblem(id, value);
    if (problem) {
      results[id] = { problem };
      return false;
    }
    void changeSetting(id, value);
    delete typed[id];
    return true;
  }

  function reset(id: AddressField) {
    delete typed[id];
    delete results[id];
    void changeSetting(id, defaultSettings[id]);
  }

  /** The same way the address is used for real. */
  async function measure(id: AddressField, address: string): Promise<number | null> {
    if (id === "stunServer") return testAddress("stun", address);
    if (id === "internetTestUrl") return testAddress("direct", address);
    if (id === "proxyTestUrl" && profileStore.isRunning) {
      return (await coreClashProxyDelayTest(DEFAULT_POLICY_TAG, address)).delay || null;
    }
    return testAddress("any", address);
  }

  async function test(id: AddressField) {
    if (results[id] === "testing" || !save(id)) return;
    const address = saved[id];
    results[id] = "testing";
    let result: Result;
    try {
      const ms = await measure(id, address);
      result = ms === null ? { problem: "No answer. Try another address." } : { ms };
    } catch (error) {
      console.error(`Testing ${id} failed`, error);
      result = { problem: "Couldn't test this address." };
    }
    // Typing or resetting meanwhile makes this answer about something else.
    if (results[id] === "testing" && saved[id] === address) results[id] = result;
  }
</script>

<Section
  title="Test addresses"
  hint="Zeytun opens these to measure speed and connection. Change one if it is blocked on your network."
>
  <div class="flex flex-col gap-6 pt-1">
    {#each FIELDS as { id, title, hint } (id)}
      {@const result = results[id]}
      {@const problem = result && result !== "testing" && "problem" in result ? result.problem : null}
      <div>
        <label for={id} class="block text-[13px] leading-5 font-medium">{title}</label>
        <p id="{id}-hint" class="text-muted-foreground text-xs">{hint}</p>
        <div class="mt-2 flex items-center gap-2.5">
          <Input
            {id}
            value={valueOf(id)}
            aria-describedby="{id}-hint {id}-result"
            aria-invalid={problem ? "true" : undefined}
            autocomplete="off"
            autocapitalize="off"
            spellcheck={false}
            class="{FIELD} min-w-0 flex-1 font-mono text-xs!"
            oninput={(event) => {
              typed[id] = event.currentTarget.value;
              delete results[id];
            }}
            onblur={() => save(id)}
            onkeydown={(event) => event.key === "Enter" && void test(id)}
          />
          {#if valueOf(id) !== defaultSettings[id]}
            <Button variant="secondary" aria-label="Reset {title}" onclick={() => reset(id)}>
              <HugeiconsIcon icon={RefreshIcon} />Reset
            </Button>
          {/if}
          <Button
            variant="secondary"
            aria-label="Test {title}"
            disabled={result === "testing"}
            onclick={() => void test(id)}
          >
            {#if result === "testing"}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={DashboardSpeed01Icon} />{/if}
            Test
          </Button>
        </div>
        <div id="{id}-result" role="status">
          {#if problem}
            <p class="text-destructive mt-2 flex items-center gap-2 text-xs">
              <HugeiconsIcon icon={Cancel01Icon} class="size-3.5" />{problem}
            </p>
          {:else if result && result !== "testing" && "ms" in result}
            <p class="text-muted-foreground mt-2 flex items-center gap-2 text-xs">
              <HugeiconsIcon icon={Tick02Icon} class="text-chart-1 size-3.5" />Answered in {result.ms} ms
            </p>
          {/if}
        </div>
      </div>
    {/each}
  </div>
</Section>
