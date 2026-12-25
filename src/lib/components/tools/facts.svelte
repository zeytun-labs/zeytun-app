<script lang="ts">
  let { items }: { items: { label: string; value: string }[] } = $props();
</script>

<dl class="flex flex-col gap-2 text-[13px] leading-5">
  {#each items as item (item.label)}
    <div class="flex items-baseline justify-between gap-4">
      <dt class="text-muted-foreground shrink-0">{item.label}</dt>
      <dd class="min-w-0 truncate text-end font-medium tabular-nums select-text" title={item.value}>{item.value}</dd>
    </div>
  {/each}
</dl>
