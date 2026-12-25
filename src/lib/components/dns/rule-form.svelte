<script lang="ts">
  import { FIELD } from "$lib/components/servers/look";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import * as Select from "$lib/components/ui/select";
  import { Spinner } from "$lib/components/ui/spinner";
  import * as Tabs from "$lib/components/ui/tabs";
  import { dnsRuleLook, readDnsRule } from "$lib/core/dns";
  import { setName } from "$lib/core/rules";
  import type { DnsRuleDto, DnsRuleKind } from "$lib/core/types";
  import LookedUpBy from "./looked-up-by.svelte";
  import { dnsView as view } from "./view.svelte";

  let { rule = null }: { rule?: DnsRuleDto | null } = $props();

  // The page makes a new form for every rule, so these are read once.
  // svelte-ignore state_referenced_locally
  let kind = $state<DnsRuleKind>(rule?.kind ?? "domain_suffix");
  // svelte-ignore state_referenced_locally
  let name = $state(rule && rule.kind !== "ruleset" ? rule.value : "");
  // svelte-ignore state_referenced_locally
  let set = $state(rule?.kind === "ruleset" ? rule.value : "");
  let target = $state<string | null>(null);
  let note = $state("");

  // The core only knows rule sets that are on.
  const sets = $derived(view.sets.filter((item) => item.enabled !== false));
  const read = $derived(readDnsRule(kind, kind === "ruleset" ? (sets.some((item) => item.tag === set) ? set : "") : name));
  const typedWrong = $derived("problem" in read && kind !== "ruleset" && name.trim() !== "");
  const problem = $derived("problem" in read ? read.problem : !rule && !target ? "Choose who looks it up" : null);
  const hint = $derived.by(() => {
    if ("problem" in read) return typedWrong ? read.problem : kind === "domain" ? "Only this name." : "Also covers names under it.";
    if (kind === "domain") return "Only this name.";
    return read.value.startsWith(".")
      ? `Only names under it, such as mail${read.value}.`
      : `Also covers names under it, such as mail.${read.value}.`;
  });

  function save() {
    if (problem || !("value" in read)) return;
    void view.saveRule(
      rule
        ? { ...rule, kind, value: read.value }
        : { kind, value: read.value, target: target!, comment: note.trim() || null, enabled: true },
      rule?.id ?? null,
    );
  }
  const cancel = () => (view.panel = rule ? { kind: "open", id: rule.id } : null);
</script>

<Panel
  title={rule ? `Edit ${dnsRuleLook(rule, view.sets).name}` : "New DNS rule"}
  subtitle={rule ? undefined : "Choose who looks up a name."}
  onclose={cancel}
>
  <form
    id="dns-rule-form"
    class="flex flex-col gap-5"
    onsubmit={(event) => {
      event.preventDefault();
      save();
    }}
  >
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">What</h3>
      <Tabs.Root value={kind} onValueChange={(value) => (kind = value as DnsRuleKind)}>
        <Tabs.List class="h-8.5! w-full" aria-label="What">
          <Tabs.Trigger value="domain_suffix" class="flex-1 text-xs">Website</Tabs.Trigger>
          <Tabs.Trigger value="domain" class="flex-1 text-xs">Exact name</Tabs.Trigger>
          <Tabs.Trigger value="ruleset" class="flex-1 text-xs">Rule set</Tabs.Trigger>
        </Tabs.List>
      </Tabs.Root>
    </div>
    {#if kind === "ruleset"}
      {#if sets.length > 0}
        <Select.Root type="single" bind:value={set}>
          <Select.Trigger class={FIELD} aria-label="Rule set">
            {@const picked = sets.find((item) => item.tag === set)}
            <span class="truncate">{picked ? setName(picked) : "Choose one"}</span>
          </Select.Trigger>
          <Select.Content>
            {#each sets as item (item.tag)}
              <Select.Item value={item.tag} label={setName(item)}>{setName(item)}</Select.Item>
            {/each}
          </Select.Content>
        </Select.Root>
      {:else}
        <p class="text-muted-foreground text-[13px] leading-5">
          You have no rule sets that are on. Add one in <a class="text-foreground underline underline-offset-4" href="/rule?tab=rulesets">Rules</a>.
        </p>
      {/if}
    {:else}
      <div>
        <!-- svelte-ignore a11y_autofocus -->
        <Input
          bind:value={name}
          class={FIELD}
          placeholder={kind === "domain" ? "nas.home" : "example.com"}
          aria-label="Name"
          aria-invalid={typedWrong}
          spellcheck={false}
          autocapitalize="off"
          autofocus
        />
        <p class="mt-2 px-1 text-xs leading-4.5 {typedWrong ? 'text-destructive' : 'text-muted-foreground'}">{hint}</p>
      </div>
    {/if}
    {#if !rule}
      <LookedUpBy value={target} onpick={(tag) => (target = tag)} />
      <label class="block">
        <span class="mb-2.5 block text-[13px] font-medium">Note</span>
        <Input bind:value={note} class={FIELD} placeholder="Optional" maxlength={200} />
      </label>
    {/if}
  </form>
  {#snippet footer()}
    <Button type="submit" form="dns-rule-form" size="lg" disabled={!!problem || view.busy} title={problem ?? undefined}>
      {#if view.busy}<Spinner class="size-4" />{/if}
      {rule ? "Save" : "Add rule"}
    </Button>
  {/snippet}
</Panel>
