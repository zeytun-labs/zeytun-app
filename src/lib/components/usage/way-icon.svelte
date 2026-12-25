<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowRight02Icon, InternetIcon } from "@hugeicons/core-free-icons";
  import { WAY_ICONS } from "$lib/components/servers/look";
  import { wayOf } from "$lib/core/groups";
  import { splitFlag } from "$lib/core/server-view";
  import type { WayRow } from "$lib/core/usage-month";
  import { profileStore } from "$lib/stores/profile.svelte";

  let { way, large = false }: { way: WayRow; large?: boolean } = $props();

  const flag = $derived(way.kind === "server" ? splitFlag(way.name).flag : null);
  const policy = $derived(profileStore.profile?.policies.find((item) => item.tag === way.id));
  const icon = $derived(
    way.kind === "direct" ? ArrowRight02Icon : policy ? WAY_ICONS[wayOf(policy)] : InternetIcon,
  );
</script>

<span
  aria-hidden="true"
  class="flex shrink-0 items-center justify-center leading-none {large
    ? 'size-10 text-[30px]'
    : 'size-7 text-xl'} {flag ? '' : `bg-muted ${large ? 'rounded-xl' : 'rounded-[9px]'}`}"
>
  {#if flag}
    {flag}
  {:else}
    <HugeiconsIcon {icon} class="text-muted-foreground {large ? 'size-5.5' : 'size-4'}" />
  {/if}
</span>
