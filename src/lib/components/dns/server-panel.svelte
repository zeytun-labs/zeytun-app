<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    ComputerIcon,
    DashboardSpeed02Icon,
    Delete02Icon,
    EthernetPortIcon,
    GlobeIcon,
    PencilEdit02Icon,
    Tick02Icon,
  } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { testDnsLookup } from "$lib/core/api";
  import { DNS_KINDS, dnsRuleLook, dnsUses, isNearby, LOCAL_NAME } from "$lib/core/dns";
  import { dnsLookupServerTag } from "$lib/core/dns-policy";
  import { dnsProtocolFromAddress, LOCAL_DNS_SERVER_TAG } from "$lib/core/dns-servers";
  import type { DnsServer } from "$lib/core/types";
  import { errorMessage } from "$lib/errors";
  import { profileStore } from "$lib/stores/profile.svelte";
  import DnsIcon from "./dns-icon.svelte";
  import { dnsView as view } from "./view.svelte";
  import Way from "./way.svelte";

  /** Null is the DNS of the system, which can't be changed here. */
  let { server }: { server: DnsServer | null } = $props();

  const tag = $derived(server?.tag ?? LOCAL_DNS_SERVER_TAG);
  const kind = $derived(server && DNS_KINDS.find((item) => item.protocol === dnsProtocolFromAddress(server.address)));
  const uses = $derived(dnsUses(view.dns, tag));
  const rules = $derived(view.rules.filter((rule) => rule.target === tag));

  let testing = $state(false);
  let answer = $state<{ ms: number } | { problem: string } | null>(null);
  // A test asks the core that runs, which may not know a new server yet.
  const cannotTest = $derived(
    !profileStore.isRunning ? "Turn Zeytun on to test it" : profileStore.pendingRestart ? "Restart to test it" : null,
  );
  async function test() {
    testing = true;
    answer = null;
    try {
      const asked = dnsLookupServerTag(tag, view.servers, profileStore.outboundMode);
      const result = await testDnsLookup("example.com", "A", asked, true);
      answer = !result.status ? { ms: result.latency_ms } : { problem: "It could not find example.com" };
    } catch (error) {
      answer = { problem: errorMessage(error) };
    } finally {
      testing = false;
    }
  }
</script>

<Panel
  title={server?.name ?? LOCAL_NAME}
  subtitle={kind?.label ?? "The DNS set in your system"}
  onclose={() => (view.panel = null)}
>
  {#snippet icon()}
    <DnsIcon icon={!server ? ComputerIcon : isNearby(server.address) ? EthernetPortIcon : GlobeIcon} size="large" />
  {/snippet}

  {#if server}
    <div>
      <h3 class="mb-1.5 text-[13px] font-medium">Address</h3>
      <p class="text-muted-foreground text-[13px] break-all select-text">{server.address}</p>
    </div>
  {/if}
  <div>
    <h3 class="mb-1.5 text-[13px] font-medium">Goes through</h3>
    <p class="flex items-center gap-2 text-[13px]"><Way {tag} show="way" /></p>
  </div>
  <div>
    <h3 class="mb-1.5 text-[13px] font-medium">Used for</h3>
    <ul class="text-muted-foreground flex flex-col gap-1 text-[13px]">
      {#if uses.isDefault}<li>Every name without a rule</li>{/if}
      {#each rules.slice(0, 5) as rule (rule.id)}
        <li>
          <button
            type="button"
            class="hover:text-foreground focus-visible:ring-ring max-w-full truncate rounded outline-none focus-visible:ring-2"
            onclick={() => view.open("rules", { kind: "open", id: rule.id })}
          >
            {dnsRuleLook(rule, view.sets).name}
          </button>
        </li>
      {/each}
      {#if rules.length > 5}<li>and {rules.length - 5} more</li>{/if}
      {#if !server}<li>Names inside your network, like printer.local</li>
      {:else if !uses.isDefault && rules.length === 0}<li>Nothing yet</li>{/if}
    </ul>
  </div>

  {#if answer}
    <p
      role="status"
      class="flex items-center gap-3 rounded-2xl px-4 py-3 text-[13px] {'ms' in answer
        ? 'bg-primary-tint'
        : 'bg-destructive-tint text-destructive'}"
    >
      {#if "ms" in answer}
        <HugeiconsIcon icon={Tick02Icon} class="text-chart-1 size-4.5 shrink-0" />
        Answered in {answer.ms} ms
      {:else}
        <span class="min-w-0 break-words">{answer.problem}</span>
      {/if}
    </p>
  {/if}

  {#snippet footer()}
    {#if !uses.isDefault}
      <Button size="lg" onclick={() => void view.setDefault(tag)}>Make it the default</Button>
    {/if}
    <Button variant="secondary" size="lg" disabled={testing || !!cannotTest} onclick={() => void test()}>
      {#if testing}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={DashboardSpeed02Icon} />{/if}
      {cannotTest ?? "Test"}
    </Button>
    {#if server}
      <div class="flex gap-2">
        <Button variant="secondary" size="lg" class="flex-1" onclick={() => (view.panel = { kind: "edit", id: server.tag })}>
          <HugeiconsIcon icon={PencilEdit02Icon} />
          Edit
        </Button>
        <Button
          variant="secondary"
          size="lg"
          class="text-destructive hover:bg-destructive-tint flex-1"
          onclick={() => void view.deleteServer(server.tag)}
        >
          <HugeiconsIcon icon={Delete02Icon} />
          Delete
        </Button>
      </div>
    {/if}
  {/snippet}
</Panel>
