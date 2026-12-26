<script lang="ts">
  import { slidingChoices } from "$lib/actions/sliding-highlight";
  import Sprite from "$lib/components/pet/sprite.svelte";
  import { PET_KINDS, PET_NAMES, petSprite, type PetChoice } from "$lib/components/pet/sprites";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { changeSetting } from "./change";

  const CHOICES: { value: PetChoice; label: string }[] = [
    ...PET_KINDS.map((kind) => ({ value: kind, label: PET_NAMES[kind] })),
    { value: "off", label: "None" },
  ];

  const chosen = $derived(settingsStore.settings.pet);

  function onArrow(event: KeyboardEvent) {
    const step = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const at = CHOICES.findIndex((choice) => choice.value === chosen);
    const next = CHOICES[(at + step + CHOICES.length) % CHOICES.length];
    (event.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-pet="${next.value}"]`)?.focus();
    void changeSetting("pet", next.value);
  }
</script>

<div
  use:slidingChoices
  role="radiogroup"
  tabindex="-1"
  aria-label="Pet"
  class="bg-background grid grid-cols-7 gap-1 rounded-[20px] p-1"
  onkeydown={onArrow}
>
  {#each CHOICES as choice (choice.value)}
    {@const checked = choice.value === chosen}
    <div class="rounded-2xl" data-item="" data-active={checked || undefined}>
      <button
        type="button"
        role="radio"
        aria-checked={checked}
        data-pet={choice.value}
        tabindex={checked ? 0 : -1}
        onclick={() => void changeSetting("pet", choice.value)}
        class="focus-visible:ring-ring flex w-full flex-col items-center gap-1.5 rounded-2xl px-1 pt-3 pb-2 outline-none focus-visible:ring-2"
      >
        <span class="flex h-11 items-end justify-center pb-0.5">
          {#if choice.value === "off"}
            <span class="border-muted-foreground/40 size-9 rounded-full border-2 border-dashed"></span>
          {:else}
            <!-- 4px cells drawn at 3px. -->
            <Sprite sprite={petSprite(choice.value)} scale={0.75} />
          {/if}
        </span>
        <span class="text-xs font-medium {checked ? '' : 'text-muted-foreground'}">{choice.label}</span>
      </button>
    </div>
  {/each}
</div>
