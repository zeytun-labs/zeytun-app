<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Delete02Icon, PencilEdit02Icon, PinIcon } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Switch } from "$lib/components/ui/switch";
  import { DAY, endsText, HOUR, isAppKind, ruleLook, splitValues, timeLeft } from "$lib/core/rules";
  import type { Rule, TempRule } from "$lib/core/types";
  import GoesThrough from "./goes-through.svelte";
  import NoteField from "./note-field.svelte";
  import RuleIcon from "./rule-icon.svelte";
  import { rulesView as view } from "./view.svelte";

  let {
    rule,
    temp = null,
    live,
    now,
  }: {
    rule: Rule;
    /** The same rule, when it is a temporary one. */
    temp?: TempRule | null;
    live: Record<string, string>;
    now: number;
  } = $props();

  const look = $derived(ruleLook(rule));
  const last = $derived(rule.kind === "FINAL");
  const values = $derived(splitValues(rule.value));
  const position = $derived(temp ? 0 : view.rules.findIndex((item) => item.id === rule.id) + 1);
  const left = $derived(temp ? timeLeft(temp, now) : null);

  const patch = (change: Partial<Rule>) =>
    void (temp ? view.patchTemp(rule.id, change) : view.patchRule(rule.id, change));

  const LONGER = [
    { label: "+1 hour", ms: HOUR },
    { label: "+1 day", ms: DAY },
    { label: "+1 week", ms: 7 * DAY },
  ];
  function extend(ms: number) {
    if (!temp) return;
    const from = temp.session ? Date.now() : Math.max(temp.expires_at, Date.now());
    void view.patchTemp(temp.id, { expires_at: from + ms, session: false });
  }
</script>

<Panel
  title={look.name}
  subtitle={look.type[0]?.toUpperCase() + look.type.slice(1)}
  onclose={temp ? undefined : () => (view.panel = null)}
>
  {#snippet icon()}<RuleIcon {rule} large />{/snippet}
  {#snippet actions()}
    {#if !last}
      <Switch
        checked={rule.enabled !== false}
        aria-label="Use this rule"
        onCheckedChange={(enabled) => patch({ enabled })}
      />
    {/if}
  {/snippet}

  {#if rule.orphaned}
    <p class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-[13px] leading-5">
      The server this rule used was deleted. Pick where it should go now.
    </p>
  {/if}

  {#if temp && left}
    <div>
      <p class="text-[28px] leading-9 font-semibold tracking-tight tabular-nums {left.soon ? 'text-warning' : ''}">
        {left.text}
      </p>
      <p class="text-muted-foreground mt-0.5 text-[13px]">
        {temp.session ? "Gone when Zeytun restarts or turns off" : endsText(temp.expires_at, now)}
      </p>
      <div class="mt-3.5 flex gap-2">
        {#each LONGER as longer (longer.label)}
          <Button variant="secondary" size="sm" class="flex-1" onclick={() => extend(longer.ms)}>
            {longer.label}
          </Button>
        {/each}
      </div>
    </div>
  {/if}

  <GoesThrough
    value={rule.orphaned ? null : rule.outbound}
    {live}
    block={!last}
    onpick={(outbound) => patch({ outbound, orphaned: false })}
  />

  {#if last}
    <p class="text-muted-foreground text-xs leading-4.5">
      This is always the last one. Apps and websites that no other rule matched go here.
    </p>
  {:else}
    {#if values.length > 1 || isAppKind(rule.kind)}
      <div>
        <h3 class="mb-2 text-[13px] font-medium">Matches</h3>
        <ul class="text-muted-foreground flex flex-col gap-1.5 text-xs leading-4.5 break-all select-text">
          {#each values.slice(0, 50) as value, i (i)}<li>{value}</li>{/each}
          {#if values.length > 50}<li>and {values.length - 50} more</li>{/if}
        </ul>
      </div>
    {/if}
    <NoteField value={rule.comment} onsave={(comment) => patch({ comment })} />
    <p class="text-muted-foreground text-xs leading-4.5">
      {#if temp}
        Temporary rules come before all others.
      {:else}
        Number {position} of {view.rules.length}. Zeytun reads the list from the top and uses the first match. Drag a
        rule to move it.
      {/if}
    </p>
  {/if}

  {#snippet footer()}
    {#if temp}
      <Button size="lg" disabled={view.busy} onclick={() => void view.keepAlways(temp)}>
        <HugeiconsIcon icon={PinIcon} />
        Keep it always
      </Button>
    {/if}
    {#if !last}
      <div class="flex gap-2">
        <Button
          variant="secondary"
          size="lg"
          class="flex-1"
          onclick={() => (view.panel = { kind: "edit", id: rule.id })}
        >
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
          {temp ? "Remove now" : "Delete"}
        </Button>
      </div>
    {/if}
  {/snippet}
</Panel>
