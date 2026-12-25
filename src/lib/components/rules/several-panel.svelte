<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowUpBigIcon, Delete02Icon, PauseIcon, PlayIcon } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { countOf } from "$lib/core/server-view";
  import GoesThrough from "./goes-through.svelte";
  import { rulesView as view } from "./view.svelte";

  let { live }: { live: Record<string, string> } = $props();

  const ids = $derived(view.chosen.map((item) => item.id));
  const noun = $derived(view.tab === "rulesets" ? "rule set" : "rule");
  const names = $derived(view.chosen.map((item) => item.name));
  const summary = $derived(
    names.length <= 3 ? names.join(", ") : `${names.slice(0, 3).join(", ")} and ${names.length - 3} more`,
  );
  const places = $derived(
    new Set(view.chosen.map((item) => (item.list === "rulesets" ? item.set.action : item.rule.outbound))),
  );
  const on = $derived(
    view.chosen.some((item) => (item.list === "rulesets" ? item.set : item.rule).enabled !== false),
  );
</script>

<Panel title="{countOf(ids.length, noun)} selected" subtitle={summary} onclose={() => view.stopPicking()}>
  <GoesThrough
    value={places.size === 1 ? [...places][0] : null}
    {live}
    label={ids.length === 1 ? "Send it through" : `Send all ${ids.length} through`}
    onpick={(outbound) => void view.change(ids, { outbound })}
  />
  {#snippet footer()}
    <div class="flex gap-2">
      <Button variant="secondary" size="lg" class="flex-1" onclick={() => void view.toTop(ids)}>
        <HugeiconsIcon icon={ArrowUpBigIcon} />
        To the top
      </Button>
      <Button variant="secondary" size="lg" class="flex-1" onclick={() => void view.change(ids, { enabled: !on })}>
        <HugeiconsIcon icon={on ? PauseIcon : PlayIcon} />
        {on ? "Turn off" : "Turn on"}
      </Button>
    </div>
    <Button
      variant="secondary"
      size="lg"
      class="text-destructive hover:bg-destructive-tint"
      onclick={() => void view.delete(ids)}
    >
      <HugeiconsIcon icon={Delete02Icon} />
      Delete {countOf(ids.length, noun)}
    </Button>
  {/snippet}
</Panel>
