<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, hint, children }: { title: string; hint?: string; children: Snippet } = $props();
</script>

<section class="flex flex-col gap-5">
  <div>
    <h2 class="text-[15px] leading-6 font-semibold">{title}</h2>
    {#if hint}<p class="text-muted-foreground text-[13px]">{hint}</p>{/if}
  </div>
  {@render children()}
</section>
