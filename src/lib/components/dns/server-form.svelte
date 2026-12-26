<script lang="ts">
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { WELL, FIELD } from "$lib/components/servers/look";
  import Mark from "$lib/components/servers/mark.svelte";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import { DNS_KINDS, suggestDnsName } from "$lib/core/dns";
  import { FOLLOW_MODE_DETOUR } from "$lib/core/dns-policy";
  import {
    dnsAddressWithoutProtocol,
    dnsProtocolFromAddress,
    normalizeDnsServerAddress,
    type DnsProtocol,
  } from "$lib/core/dns-servers";
  import type { DnsServer } from "$lib/core/types";
  import { errorMessage } from "$lib/errors";
  import ReachSelect from "./reach-select.svelte";
  import { dnsView as view } from "./view.svelte";

  let { server = null }: { server?: DnsServer | null } = $props();

  // The page makes a new form for every server, so these are read once.
  // svelte-ignore state_referenced_locally
  let protocol = $state<DnsProtocol>(server ? dnsProtocolFromAddress(server.address) : "DoH");
  // svelte-ignore state_referenced_locally
  let address = $state(server?.address ?? "");
  // svelte-ignore state_referenced_locally
  let name = $state(server?.name ?? "");
  // svelte-ignore state_referenced_locally
  let detour = $state(server ? server.detour || "direct" : FOLLOW_MODE_DETOUR);
  let more = $state(false);

  const kinds = $derived(more ? DNS_KINDS : DNS_KINDS.filter((kind, i) => i < 3 || kind.protocol === protocol));
  const suggested = $derived(suggestDnsName(address));
  const problem = $derived.by(() => {
    if (!address.trim()) return "Type the address of the server";
    try {
      normalizeDnsServerAddress(address, protocol);
      return null;
    } catch (error) {
      return errorMessage(error);
    }
  });

  function pick(next: DnsProtocol) {
    protocol = next;
    address = dnsAddressWithoutProtocol(address);
  }
  /** A pasted address says itself what kind it is. */
  function typed() {
    if (/^(https|tls|tcp|udp|quic):\/\//i.test(address.trim())) protocol = dnsProtocolFromAddress(address);
  }
  const cancel = () => (view.panel = server ? { kind: "open", id: server.tag } : null);
</script>

<Panel
  title={server ? `Edit ${server.name}` : "Add a DNS server"}
  subtitle="It turns website names into addresses."
  onclose={cancel}
>
  <form
    id="dns-server-form"
    class="flex flex-col gap-5"
    onsubmit={(event) => {
      event.preventDefault();
      if (!problem) void view.saveServer({ name: name.trim() || suggested, address, protocol, detour }, server?.tag ?? null);
    }}
  >
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Kind</h3>
      <div class={WELL}>
        <div use:slidingChoices role="radiogroup" aria-label="Kind">
          {#each kinds as kind (kind.protocol)}
            {@const on = kind.protocol === protocol}
            <button
              type="button"
              role="radio"
              aria-checked={on}
              onclick={() => !on && pick(kind.protocol)}
              class="focus-visible:ring-ring flex min-h-12.5 w-full items-center gap-3 rounded-2xl px-3.5 py-1.5 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
            >
              <span class="min-w-0 flex-1">
                <span class="block text-[13px]">{kind.label}</span>
                <span class="text-muted-foreground block text-xs">{kind.hint}</span>
              </span>
              <Mark {on} />
            </button>
          {/each}
        </div>
        {#if !more}
          <button
            type="button"
            onclick={() => (more = true)}
            class="text-muted-foreground hover:text-foreground focus-visible:ring-ring h-9 w-full rounded-2xl px-3.5 text-start text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-inset"
          >
            More kinds
          </button>
        {/if}
      </div>
    </div>

    <label class="block">
      <span class="mb-2.5 block text-[13px] font-medium">Address</span>
      <!-- svelte-ignore a11y_autofocus -->
      <Input
        bind:value={address}
        oninput={typed}
        class={FIELD}
        placeholder={DNS_KINDS.find((kind) => kind.protocol === protocol)?.placeholder}
        aria-invalid={!!problem && address.trim() !== ""}
        spellcheck={false}
        autocapitalize="off"
        autofocus={!server}
      />
      {#if problem && address.trim()}<span class="text-destructive mt-2 block px-1 text-xs leading-4.5">{problem}</span>{/if}
    </label>

    <label class="block">
      <span class="mb-2.5 block text-[13px] font-medium">Name</span>
      <Input bind:value={name} class={FIELD} placeholder={suggested || "Cloudflare"} maxlength={60} />
    </label>

    <ReachSelect value={detour} onpick={(tag) => (detour = tag)} />
  </form>

  {#snippet footer()}
    <Button type="submit" form="dns-server-form" size="lg" disabled={!!problem || view.busy} title={problem ?? undefined}>
      {#if view.busy}<Spinner class="size-4" />{/if}
      {server ? "Save" : "Add server"}
    </Button>
  {/snippet}
</Panel>
