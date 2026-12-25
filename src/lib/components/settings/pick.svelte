<script lang="ts" generics="T extends string">
  import { FIELD } from "$lib/components/servers/look";
  import * as Select from "$lib/components/ui/select";
  import { cn } from "$lib/utils";

  let {
    label,
    value,
    options,
    class: className = "w-50",
    onpick,
  }: {
    label: string;
    value: T;
    options: { value: T; label: string }[];
    class?: string;
    onpick: (value: T) => void;
  } = $props();
</script>

<Select.Root type="single" {value} onValueChange={(next) => next && onpick(next as T)}>
  <Select.Trigger class={cn(FIELD, "shrink-0", className)} aria-label={label}>
    {options.find((option) => option.value === value)?.label ?? value}
  </Select.Trigger>
  <Select.Content>
    {#each options as option (option.value)}
      <Select.Item value={option.value} label={option.label}>{option.label}</Select.Item>
    {/each}
  </Select.Content>
</Select.Root>
