<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { FIELD } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import { PROFILE_ICON_MAP, PROFILE_ICON_NAMES, type ProfileIconName } from "$lib/core/profile-icons";
  import type { ProfileMeta } from "$lib/core/types";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";
  import Choice from "./choice.svelte";
  import { profileDialogs as dialogs, switchTo } from "./dialogs.svelte";
  import Frame from "./frame.svelte";

  /** Without a profile this makes a new one. */
  let { profile = null }: { profile?: ProfileMeta | null } = $props();

  // svelte-ignore state_referenced_locally
  const editing = profile;
  const active = profileStore.activeProfile;

  let name = $state(editing?.name ?? "");
  let icon = $state<string | null>(editing?.icon ?? null);
  let start = $state<"nothing" | "copy">("nothing");
  let saving = $state(false);
  let gridElement = $state<HTMLElement | null>(null);

  const ready = $derived(name.trim().length > 0);

  $effect(() => {
    gridElement?.querySelector("[aria-checked=true]")?.scrollIntoView({ block: "nearest" });
  });

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!ready || saving) return;
    saving = true;
    try {
      if (editing) {
        await profileStore.updateProfile({ id: editing.id, name: name.trim(), icon });
        dialogs.close();
        return;
      }
      const created = await profileStore.createProfile({
        name: name.trim(),
        icon,
        copy_from: start === "copy" ? active?.id : undefined,
      });
      dialogs.close();
      appToast.success(`${created.name} was created`, {
        action: { label: "Switch to it", onClick: () => void switchTo(created.id) },
      });
    } catch (error) {
      appToast.error(error, { title: editing ? "Couldn't save it" : "Couldn't create it" });
    } finally {
      saving = false;
    }
  }

  function pickByKey(event: KeyboardEvent) {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 5, ArrowUp: -5 }[event.key];
    if (!step) return;
    event.preventDefault();
    const all: (ProfileIconName | null)[] = [null, ...PROFILE_ICON_NAMES];
    const next = all.indexOf(icon as ProfileIconName | null) + step;
    if (next < 0 || next >= all.length) return;
    icon = all[next];
    gridElement?.querySelectorAll<HTMLElement>("[role=radio]")[next]?.focus();
  }
</script>

{#snippet cell(value: ProfileIconName | null)}
  {@const on = icon === value}
  <button
    type="button"
    role="radio"
    aria-checked={on}
    aria-label={value ? value.replace(/\d*Icon$/, "").replace(/([a-z])([A-Z])/g, "$1 $2") : "First letter"}
    tabindex={on ? 0 : -1}
    onclick={() => (icon = value)}
    class="focus-visible:ring-ring flex h-13 items-center justify-center rounded-2xl border-[1.5px] transition-colors outline-none focus-visible:ring-2 {on
      ? 'border-primary bg-primary-tint'
      : 'bg-muted hover:bg-chart-5 border-transparent'}"
  >
    {#if value}
      <HugeiconsIcon icon={PROFILE_ICON_MAP[value]} class="size-5" />
    {:else}
      <span class="text-sm font-semibold">{(name.trim()[0] ?? "A").toUpperCase()}</span>
    {/if}
  </button>
{/snippet}

<form onsubmit={save} class="flex min-h-0 flex-col">
  <Frame
    title={editing ? `Edit ${editing.name}` : "New profile"}
    hint={editing ? "Its name and icon." : "Its own servers, rules and subscriptions."}
  >
    <label class="block">
      <span class="mb-2.5 block text-[13px] font-medium">Name</span>
      <!-- svelte-ignore a11y_autofocus -->
      <Input class="{FIELD} text-[13px]!" bind:value={name} autofocus maxlength={100} placeholder="Travel" />
    </label>

    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">Icon</h3>
      <div
        bind:this={gridElement}
        role="radiogroup"
        tabindex="-1"
        aria-label="Icon"
        onkeydown={pickByKey}
        class="thin-scroll grid h-42 grid-cols-5 gap-2 pe-1 pb-1"
      >
        {@render cell(null)}
        {#each PROFILE_ICON_NAMES as value (value)}
          {@render cell(value)}
        {/each}
      </div>
    </div>

    {#if !editing && active}
      <Choice
        label="Start with"
        bind:value={start}
        options={[
          { value: "nothing", title: "Nothing", hint: "Add servers and rules yourself" },
          { value: "copy", title: `A copy of ${active.name}`, hint: dialogs.hint(active.id) },
        ]}
      />
    {/if}

    {#snippet footer()}
      <Button type="submit" size="lg" disabled={!ready || saving}>
        {#if saving}<Spinner class="size-4" />{/if}
        {editing ? "Save" : "Create profile"}
      </Button>
    {/snippet}
  </Frame>
</form>
