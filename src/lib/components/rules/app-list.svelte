<script lang="ts">
  // Apps that used the network lately, as something to pick from.
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { WELL } from "$lib/components/servers/look";
  import Mark from "$lib/components/servers/mark.svelte";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Search01Icon } from "@hugeicons/core-free-icons";
  import { appMatch, appNameOf, type RuleMatch } from "$lib/core/rules";
  import { dashboardStore, type ProcessStat } from "$lib/stores/dashboardStore.svelte";
  import RuleIcon from "./rule-icon.svelte";

  let {
    chosen = null,
    filter,
    limit = 200,
    onpick,
  }: {
    chosen?: RuleMatch | null;
    /** Words typed somewhere else; without it the list has its own search. */
    filter?: string;
    limit?: number;
    onpick: (match: RuleMatch, app: ProcessStat) => void;
  } = $props();

  let typed = $state("");
  const words = $derived((filter ?? typed).trim().toLowerCase());

  // The list is sent again every second. It only changes here when an app
  // comes or goes, so rows don't move under the pointer.
  let known = $state.raw<ProcessStat[]>([]);
  $effect(() => {
    const now = dashboardStore.processes;
    const have = new Set(known.map((app) => app.path || app.name));
    const fresh = now.filter((app) => app.name && !have.has(app.path || app.name));
    if (fresh.length > 0) {
      const seen = new Set<string>();
      known = [...known, ...fresh]
        .filter((app) => !seen.has(app.path || app.name) && seen.add(app.path || app.name))
        .sort((a, b) => a.name.localeCompare(b.name));
    }
  });
  const rows = $derived(
    known
      .map((app) => ({ app, match: appMatch(app) }))
      .map((row) => ({ ...row, name: appNameOf(row.match.kind, row.match.value) || row.app.name }))
      .filter((row) => !words || `${row.name} ${row.app.name}`.toLowerCase().includes(words)),
  );
</script>

{#if filter === undefined || rows.length > 0}
  <div class={WELL}>
    {#if filter === undefined}
      <label class="text-muted-foreground flex h-10 items-center gap-2.5 px-3">
        <HugeiconsIcon icon={Search01Icon} class="size-4 shrink-0" />
        <input
          bind:value={typed}
          aria-label="Search apps"
          placeholder="Search apps"
          class="text-foreground placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
        />
      </label>
    {/if}
    <div use:slidingChoices role="group" aria-label="Apps" class={filter === undefined ? "max-h-66 thin-scroll" : ""}>
      {#each rows.slice(0, limit) as { app, match, name } (app.path || app.name)}
        {@const on = chosen?.kind === match.kind && chosen.value === match.value}
        <button
          type="button"
          aria-pressed={on}
          onclick={() => onpick(match, app)}
          class="focus-visible:ring-ring flex h-11 w-full items-center gap-3 rounded-2xl px-3 text-start text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
        >
          <RuleIcon rule={match} />
          <span class="min-w-0 flex-1 truncate">{name}</span>
          {#if filter === undefined}<Mark {on} />{/if}
        </button>
      {:else}
        <p class="text-muted-foreground px-3 py-4 text-center text-[13px] leading-5">
          {words ? `No open app matches “${typed.trim()}”` : "Apps show here once they use the internet"}
        </p>
      {/each}
    </div>
  </div>
{/if}
