<script lang="ts">
  // Sits on the top edge of the box under the power button: the pet chosen in
  // Settings, and in winter the snow it sits on.
  import { settingsStore } from "$lib/stores/settings.svelte";
  import Pet from "./pet.svelte";
  import SnowLayer from "./snow-layer.svelte";
  import { winterNow } from "./season.svelte";
  import { petSprite } from "./sprites";

  /** The pet sits this far in from the right end of the box. */
  const SEAT_RIGHT = 36;

  const pet = $derived(settingsStore.settings.pet);
  let level = $state(0);
  let root: HTMLDivElement;
  let petRef = $state<{ seatMoved: () => void }>();

  // The box changes height when Zeytun turns on or off, and the pet's seat
  // moves with it. Tell the pet, so it can take off and wait it out.
  $effect(() => {
    const wrap = root?.parentElement;
    if (!wrap) return;
    let top: number | null = null;
    const observer = new ResizeObserver(() => {
      const now = wrap.getBoundingClientRect().top;
      if (top !== null && Math.abs(now - top) > 0.5) petRef?.seatMoved();
      top = now;
    });
    observer.observe(wrap);
    return () => observer.disconnect();
  });
  // The snow's bottom is 2px below the box's top; sink 2px into it.
  const lift = $derived(winterNow.on ? Math.max(0, level - 4) : 0);
</script>

<div bind:this={root} class="pointer-events-none absolute inset-x-0 top-0 z-10 h-0">
  {#if winterNow.on}
    <SnowLayer bind:level seatRight={SEAT_RIGHT} seatWidth={pet === "off" ? 0 : petSprite(pet).w} />
  {/if}
  {#if pet !== "off"}
    {#key pet}
      <Pet bind:this={petRef} kind={pet} {lift} class="absolute bottom-0" style="right:{SEAT_RIGHT}px" />
    {/key}
  {/if}
</div>
