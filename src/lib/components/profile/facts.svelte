<script lang="ts">
  let { rows }: { rows: [string, string | number | undefined][] } = $props();
</script>

<dl class="flex flex-col gap-1.5 text-[13px]">
  {#each rows as [name, value] (name)}
    {#if value !== undefined}
      <div class="flex justify-between gap-6">
        <dt class="text-muted-foreground shrink-0">{name}</dt>
        <dd class="min-w-0 text-end break-words">{value}</dd>
      </div>
    {/if}
  {/each}
</dl>
