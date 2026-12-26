<script lang="ts">
  import Panel from "$lib/components/servers/panel.svelte";
  import { FIELD } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import * as Select from "$lib/components/ui/select";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import * as Tabs from "$lib/components/ui/tabs";
  import {
    ADVANCED_KINDS,
    advancedKind,
    DAY,
    HOUR,
    isAppKind,
    PROTOCOLS,
    readAdvanced,
    readWebsites,
    ruleLook,
    whatOf,
    type ReadResult,
    type RuleMatch,
    type RuleWhat,
  } from "$lib/core/rules";
  import type { Rule, RuleType } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import AppList from "./app-list.svelte";
  import GoesThrough from "./goes-through.svelte";
  import RuleIcon from "./rule-icon.svelte";
  import { rulesView as view } from "./view.svelte";

  let {
    rule = null,
    start = null,
    through = null,
    temporary,
    live,
  }: {
    /** The rule to edit; without it a new one is made. */
    rule?: Rule | null;
    /** What a new rule is for, when that is known already. */
    start?: RuleMatch | null;
    /** Where it goes, when that is known already. */
    through?: string | null;
    temporary: boolean;
    live: Record<string, string>;
  } = $props();

  // The page makes a new form for every rule, so these are read once.
  // svelte-ignore state_referenced_locally
  const first = rule ?? start;
  // svelte-ignore state_referenced_locally
  const firstWhat: RuleWhat = !first ? "app" : first.kind === "IP-CIDR" && !rule ? "website" : whatOf(first.kind);
  let what = $state<RuleWhat>(firstWhat);
  let app = $state.raw<RuleMatch | null>(first && isAppKind(first.kind) ? first : null);
  let sites = $state(first && firstWhat === "website" ? first.value.replaceAll(",", ", ") : "");
  let subdomains = $state(first?.kind !== "DOMAIN");
  // svelte-ignore state_referenced_locally
  let kind = $state<RuleType>(
    first && firstWhat === "advanced" ? first.kind : "IP-CIDR",
  );
  let text = $state(first && firstWhat === "advanced" ? first.value.replaceAll(",", ", ") : "");
  // svelte-ignore state_referenced_locally
  let outbound = $state<string | null>(through);

  type Keep = "always" | "session" | number;
  const CHOICES: { keep: Keep; label: string; add: string }[] = [
    { keep: "always", label: "Always", add: "Add rule" },
    { keep: HOUR, label: "1 hour", add: "Add for 1 hour" },
    { keep: 6 * HOUR, label: "6 hours", add: "Add for 6 hours" },
    { keep: DAY, label: "1 day", add: "Add for 1 day" },
    { keep: 7 * DAY, label: "7 days", add: "Add for 7 days" },
    { keep: "session", label: "Until restart", add: "Add until restart" },
  ];
  // svelte-ignore state_referenced_locally
  const choices = CHOICES.filter(({ keep }) =>
    temporary ? keep !== "always" : keep !== 6 * HOUR && keep !== 7 * DAY,
  );
  let keep = $state<Keep>(choices[0].keep);

  const advanced = $derived(advancedKind(kind));
  const read = $derived.by((): ReadResult => {
    if (what === "app") return app ? { match: app } : { problem: "Pick an app" };
    if (what === "website") return readWebsites(sites, subdomains);
    return readAdvanced(kind, text);
  });
  const problem = $derived(
    "problem" in read ? read.problem : !rule && !outbound ? "Choose where it goes" : null,
  );
  // Only say it is wrong once something was typed.
  const typedWrong = $derived(
    "problem" in read &&
      ((what === "website" && sites.trim() !== "") || (what === "advanced" && text.trim() !== "")),
  );
  const looksLikeAddress = $derived("match" in read && what === "website" && read.match.kind === "IP-CIDR");

  async function save() {
    if (problem || !("match" in read)) return;
    const match = read.match;
    if (rule) {
      const { id } = rule;
      const saved = await view.run(() =>
        temporary ? view.patchTemp(id, match) : view.patchRule(id, match),
      );
      if (saved) view.panel = { kind: "open", id };
      return;
    }
    const next = { ...match, outbound: outbound!, comment: "", enabled: true };
    if (keep === "always") await view.addRule(next);
    else {
      const session = keep === "session";
      await view.addTemp({ ...next, session, expires_at: session ? 0 : Date.now() + (keep as number) });
    }
  }

  const cancel = () => (view.panel = rule ? { kind: "open", id: rule.id } : null);
</script>

<Panel
  title={rule ? `Edit ${ruleLook(rule).name}` : temporary ? "New temporary rule" : "New rule"}
  subtitle={temporary && !rule ? "It removes itself when the time is up." : undefined}
  onclose={cancel}
>
  <form
    id="rule-form"
    class="flex flex-col gap-5"
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">What is it for?</h3>
      <Tabs.Root value={what} onValueChange={(value) => (what = value as RuleWhat)}>
        <Tabs.List class="h-8.5! w-full" aria-label="What is it for?">
          <Tabs.Trigger value="app" class="flex-1 text-xs">App</Tabs.Trigger>
          <Tabs.Trigger value="website" class="flex-1 text-xs">Website</Tabs.Trigger>
          <Tabs.Trigger value="advanced" class="flex-1 text-xs">Advanced</Tabs.Trigger>
        </Tabs.List>
      </Tabs.Root>
    </div>

    {#if what === "app"}
      {#if app}
        <div class="bg-background border-border flex items-center gap-3 rounded-[20px] border px-4 py-3">
          <RuleIcon rule={app} />
          <span class="min-w-0 flex-1 truncate text-[13px]" title={app.value}>{ruleLook(app).name}</span>
          <Button type="button" variant="ghost" size="sm" class="-me-2" onclick={() => (app = null)}>Change</Button>
        </div>
      {:else}
        <div>
          <AppList chosen={app} onpick={(match) => (app = match)} />
          <p class="text-muted-foreground mt-2 px-1 text-xs leading-4.5">
            Not here? Open the app once, or use Advanced to type the name of its file.
          </p>
        </div>
      {/if}
    {:else if what === "website"}
      <div class="flex flex-col gap-3.5">
        <div>
          <!-- svelte-ignore a11y_autofocus -->
          <Input
            bind:value={sites}
            class={FIELD}
            placeholder="example.com"
            aria-label="Website"
            aria-invalid={typedWrong}
            spellcheck={false}
            autocapitalize="off"
            autofocus
          />
          {#if typedWrong}
            <p class="text-destructive mt-2 px-1 text-xs">{problem}</p>
          {/if}
        </div>
        {#if !looksLikeAddress}
          <label class="flex items-center justify-between gap-4">
            <span>
              <span class="block text-[13px]">Include subdomains</span>
              <span class="text-muted-foreground block text-xs">Also mail.example.com and others like it</span>
            </span>
            <Switch bind:checked={subdomains} />
          </label>
        {/if}
      </div>
    {:else}
      <div class="flex flex-col gap-2.5">
        <Select.Root
          type="single"
          value={kind}
          onValueChange={(value) => {
            if (!value || value === kind) return;
            kind = value as RuleType;
            text = "";
          }}
        >
          <Select.Trigger class={FIELD} aria-label="Kind">{advanced?.label ?? kind}</Select.Trigger>
          <Select.Content>
            {#if advanced && !ADVANCED_KINDS.includes(advanced)}
              <Select.Item value={kind} label={advanced.label}>{advanced.label}</Select.Item>
            {/if}
            {#each ADVANCED_KINDS as item (item.kind)}
              <Select.Item value={item.kind} label={item.label}>{item.label}</Select.Item>
            {/each}
          </Select.Content>
        </Select.Root>
        {#if kind === "PROTOCOL"}
          <Select.Root type="single" bind:value={text}>
            <Select.Trigger class={FIELD} aria-label={advanced?.label}>
              {PROTOCOLS.find((item) => item.value === text)?.label ?? (text || "Choose one")}
            </Select.Trigger>
            <Select.Content>
              {#each PROTOCOLS as item (item.value)}
                <Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
              {/each}
            </Select.Content>
          </Select.Root>
        {:else}
          <Input
            bind:value={text}
            class={FIELD}
            placeholder={advanced?.placeholder}
            aria-label={advanced?.label}
            aria-invalid={typedWrong}
            spellcheck={false}
            autocapitalize="off"
          />
        {/if}
        <p class="px-1 text-xs leading-4.5 {typedWrong ? 'text-destructive' : 'text-muted-foreground'}">
          {typedWrong ? problem : advanced?.hint}
        </p>
      </div>
    {/if}

    {#if !rule}
      <GoesThrough value={outbound} {live} onpick={(tag) => (outbound = tag)} />

      <div>
        <h3 class="mb-2.5 text-[13px] font-medium">{temporary ? "For how long?" : "Keep it"}</h3>
        <div role="radiogroup" aria-label={temporary ? "For how long?" : "Keep it"} class="flex flex-wrap gap-2">
          {#each choices as choice (choice.keep)}
            {@const impossible = choice.keep === "session" && !profileStore.isRunning}
            <button
              type="button"
              role="radio"
              aria-checked={keep === choice.keep}
              disabled={impossible}
              title={impossible ? "Turn Zeytun on to use this" : undefined}
              onclick={() => (keep = choice.keep)}
              class="focus-visible:ring-ring h-8.5 rounded-full border px-3.5 text-xs transition-colors outline-none focus-visible:ring-2 disabled:opacity-40 {keep ===
              choice.keep
                ? 'bg-primary-tint border-primary/40'
                : 'bg-background border-border hover:bg-muted/60'}"
            >
              {choice.label}
            </button>
          {/each}
        </div>
      </div>
    {/if}
  </form>

  {#snippet footer()}
    <Button type="submit" form="rule-form" size="lg" disabled={!!problem || view.busy} title={problem ?? undefined}>
      {#if view.busy}<Spinner class="size-4" />{/if}
      {rule ? "Save" : choices.find((choice) => choice.keep === keep)?.add}
    </Button>
  {/snippet}
</Panel>
