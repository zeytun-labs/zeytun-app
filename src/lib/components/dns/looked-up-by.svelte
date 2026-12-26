<script lang="ts">
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import Dot from "$lib/components/rules/dot.svelte";
  import { placeName } from "$lib/components/rules/places";
  import { WELL } from "$lib/components/servers/look";
  import Mark from "$lib/components/servers/mark.svelte";
  import { dnsName, dnsWay } from "$lib/core/dns";
  import { LOCAL_DNS_SERVER_TAG } from "$lib/core/dns-servers";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { dnsView as view } from "./view.svelte";

  let {
    value,
    label = "Looked up by",
    block = true,
    onpick,
  }: {
    /** Null when nothing is chosen yet. */
    value: string | null;
    label?: string;
    block?: boolean;
    onpick: (tag: string) => void;
  } = $props();

  const rows = $derived([
    ...view.servers.map((server) => server.tag),
    LOCAL_DNS_SERVER_TAG,
    ...(block ? ["block"] : []),
  ]);
  function hint(tag: string) {
    if (tag === "block") return "No answer, the site will not open";
    if (tag === LOCAL_DNS_SERVER_TAG) return "The DNS set in your system";
    const way = dnsWay(tag, view.servers, profileStore.outboundMode);
    return way === "direct" ? "Direct" : `Through ${placeName(way)}`;
  }
</script>

<div>
  <h3 class="mb-2.5 text-[13px] font-medium">{label}</h3>
  <div use:slidingChoices class={WELL} role="radiogroup" aria-label={label}>
    {#each rows as tag (tag)}
      {@const on = tag === value}
      <button
        type="button"
        role="radio"
        aria-checked={on}
        onclick={() => !on && onpick(tag)}
        class="focus-visible:ring-ring flex min-h-12.5 w-full items-center gap-3 rounded-2xl px-3 py-1.5 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
      >
        <Dot to={dnsWay(tag, view.servers, profileStore.outboundMode)} />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-[13px]">{dnsName(tag, view.servers)}</span>
          <span class="text-muted-foreground block truncate text-xs">{hint(tag)}</span>
        </span>
        <Mark {on} />
      </button>
    {/each}
  </div>
</div>
