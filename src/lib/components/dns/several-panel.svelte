<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowUpBigIcon, Delete02Icon, PauseIcon, PlayIcon } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { countOf } from "$lib/core/server-view";
  import LookedUpBy from "./looked-up-by.svelte";
  import { dnsView as view, type Item } from "./view.svelte";

  const ids = $derived(view.chosen.map((item) => item.id));
  const noun = $derived(view.tab === "rules" ? "rule" : "name");
  const names = $derived(view.chosen.map((item) => item.name));
  const summary = $derived(
    names.length <= 3 ? names.join(", ") : `${names.slice(0, 3).join(", ")} and ${names.length - 3} more`,
  );
  const isOn = (item: Item) => (item.list === "rules" ? item.rule : item.host).enabled;
  const on = $derived(view.chosen.some(isOn));
  const targets = $derived(new Set(view.chosen.flatMap((item) => (item.list === "rules" ? [item.rule.target] : []))));
</script>

<Panel title="{countOf(ids.length, noun)} selected" subtitle={summary} onclose={() => view.stopPicking()}>
  {#if view.tab === "rules"}
    <LookedUpBy
      value={targets.size === 1 ? [...targets][0] : null}
      onpick={(target) => void view.changeRules(ids, { target })}
    />
  {/if}
  {#snippet footer()}
    <div class="flex gap-2">
      {#if view.tab === "rules"}
        <Button variant="secondary" size="lg" class="flex-1" onclick={() => void view.toTop(ids)}>
          <HugeiconsIcon icon={ArrowUpBigIcon} />
          To the top
        </Button>
      {/if}
      <Button variant="secondary" size="lg" class="flex-1" onclick={() => void view.turn(ids, !on)}>
        {#if on}<HugeiconsIcon icon={PauseIcon} />{:else}<HugeiconsIcon icon={PlayIcon} />{/if}
        {on ? "Turn off" : "Turn on"}
      </Button>
    </div>
    <Button variant="secondary" size="lg" class="text-destructive hover:bg-destructive-tint" onclick={() => void view.delete(ids)}>
      <HugeiconsIcon icon={Delete02Icon} />
      Delete {countOf(ids.length, noun)}
    </Button>
  {/snippet}
</Panel>
