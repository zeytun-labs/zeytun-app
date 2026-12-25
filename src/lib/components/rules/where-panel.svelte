<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, Cancel01Icon, InformationCircleIcon, Search01Icon } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { WELL } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import {
    appMatch,
    isAppKind,
    readHost,
    ruleLook,
    timeLeft,
    whichRule,
    type Question,
    type RuleMatch,
  } from "$lib/core/rules";
  import AppList from "./app-list.svelte";
  import Dot from "./dot.svelte";
  import { placeHint, placeName } from "./places";
  import RuleIcon from "./rule-icon.svelte";
  import { rulesView as view } from "./view.svelte";

  let { live, now }: { live: Record<string, string>; now: number } = $props();

  let typed = $state("");
  let app = $state.raw<{ name: string; path: string } | null>(null);

  const host = $derived(app ? null : readHost(typed));
  const question = $derived<Question | null>(
    app ? { app } : host && (host.includes(".") || host.includes(":")) ? { host } : null,
  );
  const answer = $derived(
    question ? whichRule(question, { rules: [...view.rules, ...(view.last ? [view.last] : [])], temp: view.temp }, now) : null,
  );
  const setsOn = $derived(view.sets.filter((set) => set.enabled !== false).length);
  const appRules = $derived(view.rules.some((rule) => isAppKind(rule.kind) && rule.enabled !== false));
  const match = $derived<RuleMatch | undefined>(
    app ? appMatch(app) : host ? { kind: "DOMAIN-SUFFIX", value: host } : undefined,
  );

  // The deciding rule stands out in the list on the left.
  $effect(() => {
    view.answer = answer && !answer.temporary ? answer.rule.id : null;
    return () => (view.answer = null);
  });

  const decidedBy = $derived(
    !answer
      ? ""
      : answer.temporary
        ? "Decided by a temporary rule"
        : answer.position
          ? `Decided by rule ${answer.position}`
          : "No rule matches it",
  );
  const notes = $derived(
    [
      setsOn > 0 && !answer?.temporary
        ? `Your ${setsOn === 1 ? "rule set is" : `${setsOn} rule sets are`} checked before this rule. Zeytun can't look inside ${setsOn === 1 ? "it" : "them"} here.`
        : "",
      answer && answer.maybe > 0
        ? app
          ? "Websites and ports with a rule of their own can still go elsewhere."
          : appRules
            ? "Apps with a rule of their own can still go elsewhere."
            : "Ports with a rule of their own can still go elsewhere."
        : "",
    ].filter(Boolean),
  );
</script>

<Panel title="Where does it go?" subtitle="Type a website or pick an app to see which rule decides.">
  {#if app}
    <div class="bg-background border-border flex h-11 items-center gap-3 rounded-full border ps-3.5 pe-2">
      <RuleIcon rule={appMatch(app)} />
      <span class="min-w-0 flex-1 truncate text-[13px]">{ruleLook(appMatch(app)).name}</span>
      <Button variant="ghost" size="icon-sm" aria-label="Ask about something else" onclick={() => (app = null)}>
        <HugeiconsIcon icon={Cancel01Icon} />
      </Button>
    </div>
  {:else}
    <label
      class="bg-background border-border focus-within:border-ring flex h-11 shrink-0 items-center gap-2.5 rounded-full border px-4"
    >
      <HugeiconsIcon icon={Search01Icon} class="text-muted-foreground size-4 shrink-0" />
      <input
        bind:value={typed}
        aria-label="Website or app"
        placeholder="example.com"
        spellcheck="false"
        autocapitalize="off"
        class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-[13px] outline-none"
      />
    </label>
  {/if}

  {#if answer}
    <div aria-live="polite" class="flex flex-col gap-4">
      <div class="bg-background border-border flex flex-col gap-4 rounded-[20px] border p-4">
        <div class="flex items-center gap-3">
          <Dot to={answer.rule.outbound} />
          <div class="min-w-0 flex-1">
            <p class="truncate text-lg leading-6 font-semibold">{placeName(answer.rule.outbound)}</p>
            <p class="text-muted-foreground truncate text-[13px]">
              {placeHint(answer.rule.outbound, live)}
            </p>
          </div>
        </div>
        <div class="border-border border-t pt-3.5">
          <p class="text-muted-foreground mb-1.5 text-xs">{decidedBy}</p>
          <button
            type="button"
            class="hover:bg-muted/60 focus-visible:ring-ring -mx-2 flex h-11 w-[calc(100%+1rem)] items-center gap-3 rounded-2xl px-2 text-start outline-none focus-visible:ring-2"
            onclick={() => view.open(answer.temporary ? "temp" : "rules", { kind: "open", id: answer.rule.id })}
          >
            <RuleIcon rule={answer.rule} />
            <span class="min-w-0 flex-1 truncate text-[13px] font-medium">{ruleLook(answer.rule).name}</span>
            <span class="text-muted-foreground shrink-0 text-xs">
              {answer.temporary && "expires_at" in answer.rule
                ? timeLeft(answer.rule, now).text
                : answer.rule.kind === "FINAL"
                  ? ""
                  : ruleLook(answer.rule).type}
            </span>
          </button>
        </div>
      </div>
      {#each notes as note (note)}
        <p class="text-muted-foreground flex gap-2.5 text-xs leading-4.5">
          <HugeiconsIcon icon={InformationCircleIcon} class="mt-0.5 size-4 shrink-0" />
          {note}
        </p>
      {/each}
    </div>
  {/if}

  {#if !app && !answer}
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Apps</h3>
      <AppList
        filter={typed}
        limit={typed.trim() ? 8 : 6}
        onpick={(_, picked) => {
          app = { name: picked.name, path: picked.path };
          typed = "";
        }}
      />
    </div>
  {/if}

  {#snippet footer()}
    <Button variant="secondary" size="lg" onclick={() => (view.panel = { kind: "new", match })}>
      <HugeiconsIcon icon={Add01Icon} />
      {app ? "Add a rule for this app" : question ? "Add a rule for this website" : "New rule"}
    </Button>
  {/snippet}
</Panel>
