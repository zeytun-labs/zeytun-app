<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Delete02Icon, GlobeIcon, PencilEdit02Icon, Route01Icon } from "@hugeicons/core-free-icons";
  import NoteField from "$lib/components/rules/note-field.svelte";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Switch } from "$lib/components/ui/switch";
  import { dnsRuleLook } from "$lib/core/dns";
  import type { DnsRuleDto } from "$lib/core/types";
  import DnsIcon from "./dns-icon.svelte";
  import LookedUpBy from "./looked-up-by.svelte";
  import { dnsView as view } from "./view.svelte";

  let { rule }: { rule: DnsRuleDto } = $props();
  const look = $derived(dnsRuleLook(rule, view.sets));
  const TYPES: Record<string, string> = {
    "exact name": "Only this name",
    "and subdomains": "And names under it",
    "only subdomains": "Only names under it",
    "rule set": "Rule set",
  };
</script>

<Panel title={look.name} subtitle={TYPES[look.type]} onclose={() => (view.panel = null)}>
  {#snippet icon()}<DnsIcon icon={rule.kind === "ruleset" ? Route01Icon : GlobeIcon} size="large" />{/snippet}
  {#snippet actions()}
    <Switch
      checked={rule.enabled}
      aria-label="Use this rule"
      onCheckedChange={(enabled: boolean) => void view.changeRules([rule.id], { enabled })}
    />
  {/snippet}
  <LookedUpBy value={rule.target} onpick={(target) => void view.changeRules([rule.id], { target })} />
  <NoteField value={rule.comment ?? ""} onsave={(note) => void view.changeRules([rule.id], { comment: note || null })} />
  <p class="text-muted-foreground text-xs leading-4.5">
    DNS rules only choose who finds the address. Rules choose where the connection goes.
  </p>
  {#snippet footer()}
    <div class="flex gap-2">
      <Button variant="secondary" size="lg" class="flex-1" onclick={() => (view.panel = { kind: "edit", id: rule.id })}>
        <HugeiconsIcon icon={PencilEdit02Icon} />
        Edit
      </Button>
      <Button
        variant="secondary"
        size="lg"
        class="text-destructive hover:bg-destructive-tint flex-1"
        onclick={() => void view.delete([rule.id])}
      >
        <HugeiconsIcon icon={Delete02Icon} />
        Delete
      </Button>
    </div>
  {/snippet}
</Panel>
