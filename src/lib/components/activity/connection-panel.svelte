<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, ArrowRight01Icon, Cancel01Icon, GlobeIcon } from "@hugeicons/core-free-icons";
  import { goto } from "$app/navigation";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import Dot from "$lib/components/rules/dot.svelte";
  import { placeName } from "$lib/components/rules/places";
  import RuleIcon from "$lib/components/rules/rule-icon.svelte";
  import { rulesView } from "$lib/components/rules/view.svelte";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { appTitle, deciderOf, kindOf, lastedText, siteMatch, siteOf, splitPort } from "$lib/core/connections";
  import { ruleLook, setName } from "$lib/core/rules";
  import type { ConnDto } from "$lib/core/types";
  import { formatBytes } from "$lib/utils";
  import { activityView as view, ruleForApp } from "./view.svelte";

  let { conn, now }: { conn: ConnDto; now: number } = $props();

  const site = $derived(siteOf(conn));
  const app = $derived(appTitle(conn.processName));
  const kind = $derived(kindOf(conn));
  const match = $derived(ruleForApp(conn.processName, conn.processPath));
  const decider = $derived(
    deciderOf(conn, { rules: rulesView.rules, temp: rulesView.temp, sets: rulesView.sets }),
  );
  const decided = $derived(
    {
      rule: decider.by === "rule" ? `Decided by rule ${decider.position}` : "",
      temp: "Decided by a temporary rule",
      set: "Decided by a rule set",
      last: "No rule matched, so “Everything else” decided",
      mode: "Rules were not used",
      gone: "Decided by a rule that has changed since",
    }[decider.by],
  );

  function openRule() {
    if (decider.by === "rule") rulesView.hand("rules", { kind: "open", id: decider.rule.id });
    else if (decider.by === "temp") rulesView.hand("temp", { kind: "open", id: decider.rule.id });
    else if (decider.by === "set") rulesView.hand("rulesets", { kind: "open", id: decider.set.id });
    void goto("/rule");
  }

  const time = (secs: number) => new Date(secs * 1000).toLocaleTimeString([], { hour12: false });
  const address = $derived(splitPort(conn.address));
  const rows = $derived<[string, string][]>([
    ["Downloaded", formatBytes(conn.downBytes).toString()],
    ["Uploaded", formatBytes(conn.upBytes).toString()],
    ["Address", address.port ? `${address.host}, port ${address.port}` : address.host || "Unknown"],
    ["Protocol", [conn.protocol, conn.network].filter(Boolean).join(", ").toUpperCase() || "Unknown"],
    ["Started", time(conn.createdAt)],
    ...(kind === "blocked"
      ? []
      : [
          [
            conn.endedAt ? "Was open for" : "Open for",
            lastedText((conn.endedAt ?? now / 1000) - conn.createdAt),
          ] as [string, string],
        ]),
  ]);
</script>

<Panel swap={conn.id} title={site} subtitle={kind === "closed" ? `${app}, closed` : app}>
  {#snippet icon()}
    <ProcessIcon name={conn.processName} path={conn.processPath} class="size-10 shrink-0" />
  {/snippet}

  <div class="bg-background border-border rounded-[20px] border p-4">
    <div class="flex min-w-0 items-center gap-2.5">
      <Dot to={conn.policy} />
      <span class="truncate text-[15px] font-semibold">{placeName(conn.route)}</span>
      {#if conn.policy !== conn.route}
        <span class="text-muted-foreground min-w-0 shrink-[2] truncate text-[13px]">{placeName(conn.policy)}</span>
      {/if}
    </div>
    <p class="text-muted-foreground mt-3 text-xs">{decided}</p>
    {#if decider.by === "rule" || decider.by === "temp" || decider.by === "set"}
      <button
        type="button"
        onclick={openRule}
        class="hover:bg-muted/60 focus-visible:ring-ring -mx-2 mt-1 -mb-2 flex h-10 w-[calc(100%+1rem)] items-center gap-3 rounded-2xl px-2 text-start text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-inset"
      >
        {#if decider.by === "set"}
          <RuleIcon rule={{ kind: "GEOSITE", value: "" }} />
          <span class="min-w-0 flex-1 truncate font-medium">{setName(decider.set)}</span>
        {:else}
          {@const look = ruleLook(decider.rule)}
          <RuleIcon rule={decider.rule} />
          <span class="flex min-w-0 flex-1 items-baseline gap-2">
            <span class="truncate font-medium">{look.name}</span>
            <span class="text-muted-foreground min-w-0 shrink-[4] truncate">{look.type}</span>
          </span>
        {/if}
        <HugeiconsIcon icon={ArrowRight01Icon} class="text-muted-foreground size-4 shrink-0" />
      </button>
    {/if}
  </div>

  <dl class="flex flex-col gap-2 text-[13px]">
    {#each rows as [label, value] (label)}
      <div class="flex justify-between gap-4">
        <dt class="text-muted-foreground shrink-0">{label}</dt>
        <dd class="min-w-0 text-end break-all tabular-nums select-text">{value}</dd>
      </div>
    {/each}
  </dl>

  {#snippet footer()}
    <Button variant="secondary" size="lg" onclick={() => view.newRule(siteMatch(site))}>
      <HugeiconsIcon icon={GlobeIcon} />
      New rule for this website
    </Button>
    {#if match}
      <Button variant="secondary" size="lg" class="min-w-0" onclick={() => view.newRule(match)}>
        <HugeiconsIcon icon={Add01Icon} />
        <span class="truncate">New rule for {app}</span>
      </Button>
    {/if}
    {#if kind === "open"}
      <Button
        variant="ghost"
        size="lg"
        class="text-destructive hover:text-destructive hover:bg-destructive-tint [&_svg]:text-destructive self-start px-3"
        onclick={() => void view.close([conn.id])}
      >
        <HugeiconsIcon icon={Cancel01Icon} />
        Close connection
      </Button>
    {/if}
  {/snippet}
</Panel>
