<script lang="ts">
  import { groupTags, placeName } from "$lib/components/rules/places";
  import { FIELD } from "$lib/components/servers/look";
  import * as Select from "$lib/components/ui/select";
  import { FOLLOW_MODE_DETOUR } from "$lib/core/dns-policy";
  import { profileStore } from "$lib/stores/profile.svelte";

  let { value, onpick }: { value: string; onpick: (tag: string) => void } = $props();

  const groups = $derived(groupTags());
  const servers = $derived(profileStore.proxies.filter((proxy) => proxy.enabled && proxy.available));
  const nameOf = (tag: string) => (tag === FOLLOW_MODE_DETOUR ? "Follow the connection" : placeName(tag));
  // One that was turned off or deleted still has to show.
  const other = $derived(
    [FOLLOW_MODE_DETOUR, "direct", ...groups].includes(value) || servers.some((proxy) => proxy.tag === value)
      ? null
      : value,
  );
  const HINTS: Record<string, string> = {
    [FOLLOW_MODE_DETOUR]: "Goes through your server. If you send everything direct, this goes direct too.",
    direct: "Goes around your server, so your network can see which DNS server you use.",
  };
</script>

<div>
  <h3 class="mb-2.5 text-[13px] font-medium">Reach it through</h3>
  <Select.Root type="single" {value} onValueChange={(tag) => tag && tag !== value && onpick(tag)}>
    <Select.Trigger class={FIELD} aria-label="Reach it through"><span class="truncate">{nameOf(value)}</span></Select.Trigger>
    <Select.Content>
      {#each [FOLLOW_MODE_DETOUR, "direct", ...(other ? [other] : [])] as tag (tag)}
        <Select.Item value={tag} label={nameOf(tag)}>{nameOf(tag)}</Select.Item>
      {/each}
      <Select.Group>
        <Select.Label>Groups</Select.Label>
        {#each groups as tag (tag)}<Select.Item value={tag} label={nameOf(tag)}>{nameOf(tag)}</Select.Item>{/each}
      </Select.Group>
      {#if servers.length > 0}
        <Select.Group>
          <Select.Label>Servers</Select.Label>
          {#each servers as { tag, title } (tag)}<Select.Item value={tag} label={title}>{title}</Select.Item>{/each}
        </Select.Group>
      {/if}
    </Select.Content>
  </Select.Root>
  {#if HINTS[value]}<p class="text-muted-foreground mt-2 px-1 text-xs leading-4.5">{HINTS[value]}</p>{/if}
</div>
