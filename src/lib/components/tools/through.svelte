<script lang="ts">
  // Where a test goes: directly, a group, or one server.
  import { groupTags, placeName } from "$lib/components/rules/places";
  import { FIELD } from "$lib/components/servers/look";
  import * as Select from "$lib/components/ui/select";
  import { profileStore } from "$lib/stores/profile.svelte";

  let { value = $bindable() }: { value: string } = $props();

  const servers = $derived(profileStore.proxies.filter((proxy) => proxy.enabled && proxy.available));
</script>

<Select.Root type="single" bind:value>
  <Select.Trigger class={FIELD} aria-label="Test through">
    <span class="truncate">{placeName(value)}</span>
  </Select.Trigger>
  <Select.Content class="max-h-80">
    <Select.Group>
      <Select.Item value="direct" label="Direct">Direct</Select.Item>
      {#each groupTags() as tag (tag)}
        <Select.Item value={tag} label={placeName(tag)}>{placeName(tag)}</Select.Item>
      {/each}
    </Select.Group>
    {#if servers.length > 0}
      <Select.Group>
        <Select.GroupHeading>Servers</Select.GroupHeading>
        {#each servers as server (server.tag)}
          <Select.Item value={server.tag} label={server.title}>{server.title}</Select.Item>
        {/each}
      </Select.Group>
    {/if}
  </Select.Content>
</Select.Root>
