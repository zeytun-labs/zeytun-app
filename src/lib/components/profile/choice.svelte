<script lang="ts" generics="T extends string">
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import { WELL } from "$lib/components/servers/look";
  import Mark from "$lib/components/servers/mark.svelte";

  let {
    label,
    options,
    value = $bindable(),
  }: { label: string; options: { value: T; title: string; hint: string }[]; value: T } = $props();

  function onkeydown(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const at = options.findIndex((option) => option.value === value);
    const next = (at + step + options.length) % options.length;
    value = options[next].value;
    (event.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[role=radio]")[next]?.focus();
  }
</script>

<div>
  <h3 class="mb-2.5 text-[13px] font-medium">{label}</h3>
  <div use:slidingChoices class={WELL} role="radiogroup" tabindex="-1" aria-label={label} {onkeydown}>
    {#each options as option (option.value)}
      {@const on = option.value === value}
      <button
        type="button"
        role="radio"
        aria-checked={on}
        tabindex={on ? 0 : -1}
        onclick={() => (value = option.value)}
        class="focus-visible:ring-ring flex min-h-13 w-full items-center gap-3 rounded-2xl px-3.5 py-2 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
data-item
data-active={on || undefined}
      >
        <span class="min-w-0 flex-1">
          <span class="block truncate text-[13px] font-medium">{option.title}</span>
          <span class="text-muted-foreground block text-xs">{option.hint}</span>
        </span>
        <Mark {on} />
      </button>
    {/each}
  </div>
</div>
