<script lang="ts">
  import type { DnsLookupResult } from "$lib/core/api";
  import { isFakeIp, lookupRecords } from "$lib/core/dns-diagnostics";
  import { dnsResolverLabel } from "$lib/core/dns-policy";
  import { profileStore } from "$lib/stores/profile.svelte";

  let {
    title,
    result,
    error,
    system = false,
  }: { title: string; result: DnsLookupResult | null; error: string | null; system?: boolean } = $props();

  const servers = $derived(profileStore.profile?.dns?.servers ?? []);
  const records = $derived(result ? lookupRecords(result) : []);
  const answers = $derived(records.filter((record) => record.section === "answer" && record.record_type === result?.record_type));
  const shown = $derived([...new Set(answers.map((record) => record.data))]);
  const fake = $derived(shown.some(isFakeIp));
  const trace = $derived(result?.trace ?? null);

  const nothing = $derived.by(() => {
    if (!result) return "";
    if (result.status === 3) return "This name does not exist";
    if (result.status === 5) return "Refused to answer";
    if (result.status) return "The lookup failed";
    return "No address of this kind";
  });
  const who = $derived.by(() => {
    if (system) return fake ? "Your system asks Zeytun, so it got a stand-in address" : "The DNS set in your system";
    if (fake) return "Stand-in address from FakeIP";
    const name = dnsResolverLabel(trace?.server || result?.server_used, servers);
    return trace?.cache_hit ? `Remembered from ${name}` : `Answered by ${name}`;
  });
  const details = $derived(
    [
      ["Rule", trace?.rule],
      ["Asked with", trace?.transport],
      ["Remembered for", result?.ttl != null ? `${result.ttl} seconds` : null],
    ].filter((entry): entry is [string, string] => !!entry[1]),
  );
  // An alias on the way to the address, and anything else that came along.
  const others = $derived(records.filter((record) => !answers.includes(record)));
</script>

<section class="bg-background rounded-[20px] px-4 py-3.5" aria-label={title}>
  <header class="text-muted-foreground flex justify-between gap-3 text-xs">
    <h3>{title}</h3>
    {#if result}<span class="tabular-nums">{result.latency_ms} ms</span>{/if}
  </header>
  {#if error}
    <p class="text-destructive mt-1.5 text-[13px] leading-5 break-words select-text">{error}</p>
  {:else if result}
    {#if shown.length > 0}
      <p class="mt-1 text-[15px] leading-6 font-semibold break-all tabular-nums select-text">{shown[0]}</p>
      {#each shown.slice(1, 6) as address (address)}
        <p class="text-[13px] leading-5 break-all tabular-nums select-text">{address}</p>
      {/each}
      {#if shown.length > 6}<p class="text-muted-foreground text-xs">and {shown.length - 6} more</p>{/if}
    {:else}
      <p class="mt-1 text-[15px] leading-6 font-semibold">{nothing}</p>
    {/if}
    <p class="text-muted-foreground mt-0.5 text-xs leading-4.5">{who}</p>
    {#if details.length > 0 || others.length > 0}
      <details class="text-muted-foreground mt-2 text-xs">
        <summary class="focus-visible:ring-ring hover:text-foreground w-fit cursor-pointer rounded outline-none focus-visible:ring-2">
          Details
        </summary>
        <dl class="mt-2 flex flex-col gap-1.5 select-text">
          {#each details as [label, value] (label)}
            <div class="flex gap-3"><dt class="w-26 shrink-0">{label}</dt><dd class="text-foreground min-w-0 break-all">{value}</dd></div>
          {/each}
          {#each others as record, i (i)}
            <div class="flex gap-3">
              <dt class="w-26 shrink-0">{record.record_type}</dt>
              <dd class="text-foreground min-w-0 break-all">{record.data}</dd>
            </div>
          {/each}
        </dl>
      </details>
    {/if}
  {/if}
</section>
