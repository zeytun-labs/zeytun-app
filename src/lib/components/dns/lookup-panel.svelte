<script lang="ts">
  import { onDestroy } from "svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowRight02Icon, Delete02Icon, Search01Icon } from "@hugeicons/core-free-icons";
  import { FIELD } from "$lib/components/servers/look";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import * as Select from "$lib/components/ui/select";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import {
    flushDnsCache,
    testDnsLookup,
    testSystemDnsLookup,
    type DnsLookupResult,
    type DnsRecordType,
  } from "$lib/core/api";
  import { LOCAL_NAME, readDnsName } from "$lib/core/dns";
  import { compareDnsAnswers } from "$lib/core/dns-diagnostics";
  import { dnsLookupServerTag } from "$lib/core/dns-policy";
  import { LOCAL_DNS_SERVER_TAG } from "$lib/core/dns-servers";
  import { errorMessage } from "$lib/errors";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";
  import Answer from "./answer.svelte";
  import { dnsView as view } from "./view.svelte";

  const TYPES: { id: DnsRecordType; label: string; hint: string }[] = [
    { id: "A", label: "IPv4", hint: "IPv4 address" },
    { id: "AAAA", label: "IPv6", hint: "IPv6 address" },
    { id: "CNAME", label: "Alias", hint: "Other name (alias)" },
  ];
  const USUAL = "usual";
  type Got = { result: DnsLookupResult | null; error: string | null };

  let text = $state("");
  let type = $state<DnsRecordType>("A");
  let ask = $state(USUAL);
  let problem = $state<string | null>(null);
  let looking = $state(false);
  let mine = $state.raw<Got | null>(null);
  let system = $state.raw<Got | null>(null);
  let clearing = $state(false);

  const dns = $derived(view.dns);
  const running = $derived(profileStore.isRunning);
  const asks = $derived([
    { id: USUAL, label: "As usual" },
    ...view.servers.map((server) => ({ id: server.tag, label: server.name })),
    { id: LOCAL_DNS_SERVER_TAG, label: LOCAL_NAME },
  ]);
  const comparison = $derived.by(() => {
    if (!mine?.result || !system?.result) return null;
    const kind = compareDnsAnswers(mine.result, system.result);
    if (kind === "same") return "Both got the same address.";
    // Stand-in addresses are explained on the card itself.
    if (kind === "different") return "Two addresses for one website are normal: big sites have many.";
    return null;
  });

  // Only the newest question may answer, also after the panel is gone.
  let turn = 0;
  onDestroy(() => turn++);

  const get = (question: Promise<DnsLookupResult>): Promise<Got> =>
    question.then(
      (result) => ({ result, error: null }),
      (error) => ({ result: null, error: errorMessage(error) }),
    );

  async function look() {
    const read = readDnsName(text);
    problem = "problem" in read ? read.problem : null;
    const mineNow = ++turn;
    if (!("value" in read)) {
      // An answer for the name before this one would be misleading.
      mine = system = null;
      looking = false;
      return;
    }
    looking = true;
    const usual = ask === USUAL;
    const server = usual ? null : dnsLookupServerTag(ask, view.servers, profileStore.outboundMode);
    const [ours, theirs] = await Promise.all([
      running
        ? get(testDnsLookup(read.value, type, server, !usual))
        : Promise.resolve({ result: null, error: "Turn Zeytun on to ask it." }),
      // The system does not tell about aliases.
      usual && type !== "CNAME" ? get(testSystemDnsLookup(read.value, type)) : null,
    ]);
    if (turn !== mineNow) return;
    mine = ours;
    system = theirs;
    looking = false;
  }

  function again() {
    if (mine) void look();
  }

  async function clear() {
    clearing = true;
    try {
      await flushDnsCache();
      appToast.success("DNS cache cleared");
    } catch (error) {
      appToast.error(error, { title: "Couldn't clear the DNS cache" });
    } finally {
      clearing = false;
    }
  }
</script>

<Panel title="Look up a name" subtitle="See the address each side gets.">
  <form
    class="flex flex-col gap-2.5"
    onsubmit={(event) => {
      event.preventDefault();
      void look();
    }}
  >
    <div
      class="bg-background border-border focus-within:border-ring flex h-9.5 items-center gap-2.5 rounded-full border ps-3.5 pe-1"
    >
      <HugeiconsIcon icon={Search01Icon} class="text-muted-foreground size-4 shrink-0" />
      <input
        bind:value={text}
        aria-label="Name to look up"
        aria-invalid={!!problem}
        placeholder="github.com"
        spellcheck="false"
        autocapitalize="off"
        class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
      />
      <Select.Root
        type="single"
        value={type}
        onValueChange={(value) => {
          if (!value) return;
          type = value as DnsRecordType;
          again();
        }}
      >
        <Select.Trigger size="sm" aria-label="What to look for" class="h-7! gap-1 rounded-full border-0 bg-transparent! px-2 text-xs">
          {TYPES.find((item) => item.id === type)?.label}
        </Select.Trigger>
        <Select.Content align="end">
          {#each TYPES as item (item.id)}<Select.Item value={item.id} label={item.hint}>{item.hint}</Select.Item>{/each}
        </Select.Content>
      </Select.Root>
      <Button type="submit" size="icon-xs" class="size-7.5" aria-label="Look up" disabled={looking || !text.trim()}>
        {#if looking}<Spinner class="size-3.5" />{:else}<HugeiconsIcon icon={ArrowRight02Icon} />{/if}
      </Button>
    </div>
    {#if problem}<p role="alert" class="text-destructive px-1 text-xs">{problem}</p>{/if}
    <Select.Root
      type="single"
      value={ask}
      onValueChange={(value) => {
        if (!value) return;
        ask = value;
        again();
      }}
    >
      <Select.Trigger class={FIELD} aria-label="Who to ask">
        <span class="truncate"><span class="text-muted-foreground">Ask</span> {asks.find((item) => item.id === ask)?.label ?? "As usual"}</span>
      </Select.Trigger>
      <Select.Content>
        {#each asks as item (item.id)}<Select.Item value={item.id} label={item.label}>{item.label}</Select.Item>{/each}
      </Select.Content>
    </Select.Root>
  </form>

  <div aria-live="polite" class="flex flex-col gap-2.5 {looking ? 'opacity-60' : ''}">
    {#if mine}<Answer title="Zeytun" {...mine} />{/if}
    {#if system}<Answer title={LOCAL_NAME} {...system} system />{/if}
    {#if comparison}<p class="text-muted-foreground px-1 text-xs leading-4.5">{comparison}</p>{/if}
    {#if mine && profileStore.pendingRestart && running}
      <p class="text-muted-foreground px-1 text-xs leading-4.5">Your last changes are not used yet. Restart first.</p>
    {/if}
  </div>

  {#snippet footer()}
    <label class="flex items-center gap-4 pb-2">
      <span class="min-w-0 flex-1">
        <span class="block text-[13px] font-medium">FakeIP</span>
        <span class="text-muted-foreground block text-xs leading-4.5">
          {dns.fake_ip && profileStore.outboundMode === "direct"
            ? "Not used while everything goes direct."
            : "Answers at once with a stand-in address, so rules always see the website name."}
        </span>
      </span>
      <Switch
        checked={dns.fake_ip ?? false}
        disabled={!profileStore.profile}
        onCheckedChange={(on: boolean) => void view.setFakeIp(on)}
      />
    </label>
    <Button
      variant="secondary"
      size="lg"
      disabled={!running || clearing}
      title={running ? undefined : "Turn Zeytun on first"}
      onclick={() => void clear()}
    >
      {#if clearing}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={Delete02Icon} />{/if}
      Clear DNS cache
    </Button>
  {/snippet}
</Panel>
