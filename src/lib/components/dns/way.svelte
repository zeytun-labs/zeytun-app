<script lang="ts">
  // The dot and name of where questions to a DNS server go.
  import Dot from "$lib/components/rules/dot.svelte";
  import { placeName } from "$lib/components/rules/places";
  import { dnsName, dnsWay } from "$lib/core/dns";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { dnsView as view } from "./view.svelte";

  let { tag, show }: { tag: string; show: "server" | "way" } = $props();
  const way = $derived(dnsWay(tag, view.servers, profileStore.outboundMode));
</script>

<Dot to={way} />
<span class="truncate">{show === "way" ? placeName(way) : dnsName(tag, view.servers)}</span>
