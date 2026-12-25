<script lang="ts">
  import { FIELD } from "$lib/components/servers/look";
  import * as Select from "$lib/components/ui/select";
  import { groupTags, placeName } from "./places";

  let { value, onpick }: { value: string; onpick: (tag: string) => void } = $props();

  const tags = $derived([...new Set(["direct", ...groupTags(), value])]);
</script>

<Select.Root type="single" {value} onValueChange={(tag) => tag && tag !== value && onpick(tag)}>
  <Select.Trigger class={FIELD} aria-label="Download through">{placeName(value)}</Select.Trigger>
  <Select.Content>
    {#each tags as tag (tag)}
      <Select.Item value={tag} label={placeName(tag)}>{placeName(tag)}</Select.Item>
    {/each}
  </Select.Content>
</Select.Root>
