<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Add01Icon,
    ArrowDown02Icon,
    ArrowUp02Icon,
    Delete02Icon,
    PencilEdit02Icon,
    Tick02Icon,
  } from "@hugeicons/core-free-icons";
  import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Avatar from "./profile/avatar.svelte";
  import { profileDialogs as dialogs, switchTo } from "./profile/dialogs.svelte";

  const active = $derived(profileStore.activeProfile);
  const profiles = $derived(profileStore.profiles);
</script>

<DropdownMenu.Root onOpenChange={(open) => open && void dialogs.loadCounts()}>
  <DropdownMenu.Trigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        aria-label={`Profiles, now ${active?.name ?? "none"}`}
        title={active?.name}
        class="bg-card hover:bg-muted aria-expanded:bg-muted focus-visible:ring-ring flex size-10 items-center justify-center rounded-full border transition-colors outline-none focus-visible:ring-2"
      >
        <Avatar name={active?.name ?? "?"} icon={active?.icon} />
      </button>
    {/snippet}
  </DropdownMenu.Trigger>
  <DropdownMenu.Content
    class="bg-card border-border flex w-80 flex-col rounded-[28px] p-3 before:hidden"
    side="right"
    align="end"
    sideOffset={16}
    collisionPadding={20}
  >
    <div class="shrink-0 px-3 pt-1.5 pb-3">
      <div class="text-[15px] font-semibold">Profiles</div>
      <p class="text-muted-foreground mt-0.5 text-xs leading-4">
        Each profile has its own servers, rules and subscriptions.
      </p>
    </div>
    <DropdownMenu.RadioGroup
      value={active?.id ?? ""}
      class="thin-scroll -me-2 max-h-60 shrink-0"
      aria-label="Profiles"
    >
      {#each profiles as profile (profile.id)}
        <DropdownMenu.Item
          role="menuitemradio"
          aria-checked={profile.is_active}
          class="h-14 gap-3 {profile.is_active ? 'bg-muted' : ''}"
          onSelect={() => !profile.is_active && void switchTo(profile.id)}
        >
          <span class="flex size-8 shrink-0 items-center justify-center rounded-xl {profile.is_active ? '' : 'bg-muted'}">
            <Avatar name={profile.name} icon={profile.icon} />
          </span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13px]">{profile.name}</span>
            <span class="text-muted-foreground block h-4 text-xs font-normal">{dialogs.hint(profile.id)}</span>
          </span>
          {#if profile.is_active}<HugeiconsIcon icon={Tick02Icon} />{/if}
        </DropdownMenu.Item>
      {/each}
    </DropdownMenu.RadioGroup>
    <DropdownMenu.Separator class="mx-0 my-1.5" />
    <DropdownMenu.Item class="h-9.5 text-[13px]" onSelect={() => dialogs.show({ kind: "new" })}>
      <HugeiconsIcon icon={Add01Icon} />
      New profile
    </DropdownMenu.Item>
    <DropdownMenu.Item class="h-9.5 text-[13px]" onSelect={() => dialogs.show({ kind: "import" })}>
      <HugeiconsIcon icon={ArrowDown02Icon} />
      Import from a file
    </DropdownMenu.Item>
    {#if active}
      <DropdownMenu.Item class="h-9.5 text-[13px]" onSelect={() => dialogs.show({ kind: "export", id: active.id })}>
        <HugeiconsIcon icon={ArrowUp02Icon} />
        <span class="truncate">Export {active.name}</span>
      </DropdownMenu.Item>
      <DropdownMenu.Item class="h-9.5 text-[13px]" onSelect={() => dialogs.show({ kind: "edit", id: active.id })}>
        <HugeiconsIcon icon={PencilEdit02Icon} />
        Change name or icon
      </DropdownMenu.Item>
      <DropdownMenu.Item
        variant="destructive"
        class="h-9.5 text-[13px]"
        disabled={profiles.length < 2}
        onSelect={() => dialogs.show({ kind: "delete", id: active.id })}
      >
        <HugeiconsIcon icon={Delete02Icon} />
        <span class="truncate">Delete {active.name}</span>
      </DropdownMenu.Item>
    {/if}
  </DropdownMenu.Content>
</DropdownMenu.Root>
