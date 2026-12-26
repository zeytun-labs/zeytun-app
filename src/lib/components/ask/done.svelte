<script lang="ts">
  // What was just answered, for a few seconds, with a way back.
  import { enter } from "$lib/actions/enter";
  import ProcessIcon from "$lib/components/process-icon.svelte";
  import { placeName } from "$lib/components/rules/places";
  import { Button } from "$lib/components/ui/button";
  import type { AskState } from "$lib/core/api";
  import { answeredText, keepLabel } from "$lib/core/connection-ask";
  import { errorMessage } from "$lib/errors";

  let {
    answered,
    onundo,
  }: { answered: NonNullable<AskState["answered"]>; onundo: () => Promise<void> } = $props();

  let problem = $state("");
  const first = $derived(answered.apps[0]);
  const note = $derived(
    answered.keep === "always"
      ? !answered.site && answered.apps.length > 1
        ? `${answered.apps.length} rules added`
        : "Rule added"
      : answered.keep === "restart"
        ? "Until restart"
        : `For ${keepLabel(answered.keep)}`,
  );
</script>

<div
  role="status"
  class="bg-card text-card-foreground border-border flex min-h-16.5 items-center gap-3 rounded-[20px] border p-3.5 shadow-[0_6px_14px_rgb(0_0_0/0.28)]"
>
  <!-- The next answer takes the place of this one. -->
  <div class="flex min-w-0 flex-1 items-center gap-3" use:enter={{ key: `${first?.path} ${answered.to}` }}>
    <ProcessIcon name={first?.name} path={first?.path} class="size-8 shrink-0" />
    <div class="min-w-0 flex-1">
      <p class="truncate text-[13px] font-medium">{answeredText(answered, placeName(answered.to))}</p>
      <p class="text-muted-foreground truncate text-xs">{problem || note}</p>
    </div>
  </div>
  {#if answered.can_undo}
    <Button
      variant="secondary"
      size="lg"
      onclick={() => onundo().catch((error) => (problem = errorMessage(error)))}>Undo</Button
    >
  {/if}
</div>
