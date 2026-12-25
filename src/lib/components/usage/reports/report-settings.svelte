<script lang="ts">
  import Panel from "$lib/components/servers/panel.svelte";
  import { FIELD } from "$lib/components/servers/look";
  import * as Select from "$lib/components/ui/select";
  import { Switch } from "$lib/components/ui/switch";
  import { settingsStore } from "$lib/stores/settings.svelte";

  const settings = $derived(settingsStore.settings);
  const HOURS = [2, 3, 4, 6];
  const hoursText = (hours: number) => `${hours} hours without using it`;

  function saved() {
    settingsStore.save();
    settingsStore.syncNightReport().catch((error) => console.error("Failed to set up Night Report:", error));
  }

  type Toggle = "nightReport" | "nightSkipQuiet" | "wrappedMonthly" | "wrappedYearly" | "hideSitesWhenSharing";
</script>

{#snippet toggle(key: Toggle, title: string, hint: string, disabled = false)}
  <label class="flex items-center gap-4 text-[13px] {disabled ? 'opacity-50' : ''}">
    <span class="min-w-0 flex-1">
      <span class="block font-medium">{title}</span>
      <span class="text-muted-foreground block text-xs">{hint}</span>
    </span>
    <Switch
      {disabled}
      checked={settings[key]}
      onCheckedChange={(on: boolean) => {
        settingsStore.settings[key] = on;
        saved();
      }}
    />
  </label>
{/snippet}

<Panel title="When to make reports" subtitle="Turn off what you don't want">
  {@render toggle("nightReport", "Night Report", "After a night away from the computer")}
  <div class={settings.nightReport ? "" : "opacity-50"}>
    <h3 class="mb-2.5 text-[13px] font-medium">You are away after</h3>
    <Select.Root
      type="single"
      disabled={!settings.nightReport}
      value={String(settings.nightAwayHours)}
      onValueChange={(value) => {
        if (!value) return;
        settingsStore.settings.nightAwayHours = Number(value);
        saved();
      }}
    >
      <Select.Trigger class={FIELD} aria-label="You are away after">{hoursText(settings.nightAwayHours)}</Select.Trigger>
      <Select.Content>
        {#each HOURS as hours (hours)}
          <Select.Item value={String(hours)} label={hoursText(hours)}>{hoursText(hours)}</Select.Item>
        {/each}
      </Select.Content>
    </Select.Root>
  </div>
  {@render toggle("nightSkipQuiet", "Skip quiet nights", "No message when little happened", !settings.nightReport)}
  {@render toggle("wrappedMonthly", "Monthly Wrapped", "On the first day of each month")}
  {@render toggle("wrappedYearly", "Yearly Wrapped", "On December 31")}
  {@render toggle("hideSitesWhenSharing", "Hide site names when sharing", "Images show only apps and totals")}
</Panel>
