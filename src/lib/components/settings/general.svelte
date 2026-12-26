<script lang="ts">
  import { disable, enable } from "@tauri-apps/plugin-autostart";
  import * as Tabs from "$lib/components/ui/tabs";
  import { Switch } from "$lib/components/ui/switch";
  import { coreSetHideOnClose, coreSetLogLevel } from "$lib/core/api";
  import { platform } from "$lib/platform";
  import type { OpenAs } from "$lib/power";
  import { playSound } from "$lib/sounds";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { themePreference, type Theme } from "$lib/theme.svelte";
  import { changeSetting } from "./change";
  import PetPicker from "./pet-picker.svelte";
  import Pick from "./pick.svelte";
  import Row from "./row.svelte";
  import Section from "./section.svelte";

  const settings = $derived(settingsStore.settings);

  const OPEN_AS: { value: OpenAs; label: string; hint: string }[] = [
    { value: "last", label: "Restore last state", hint: "Go back to on or off, the way you left it." },
    { value: "on", label: "Turn on", hint: "Zeytun turns on every time it opens." },
    { value: "off", label: "Stay off", hint: "Zeytun waits until you turn it on." },
  ];
  const THEMES: { value: Theme; label: string }[] = [
    { value: "light", label: "Light" },
    { value: "dark", label: "Dark" },
    { value: "system", label: "Same as system" },
  ];
  const DETAIL = [
    { value: "error", label: "Only errors" },
    { value: "warn", label: "Warnings" },
    { value: "info", label: "Info" },
    { value: "debug", label: "Debug" },
    { value: "trace", label: "Everything" },
  ];
  // Older versions also offered these two; both log less than errors do.
  const detail = $derived(
    settings.logLevel === "fatal" || settings.logLevel === "panic" ? "error" : settings.logLevel,
  );

  function setDetail(level: string) {
    void changeSetting("logLevel", level, async () => {
      await coreSetLogLevel(level);
      await profileStore.refresh();
    });
  }
</script>

<Section title="Starting up">
  <Row label title="Open Zeytun when you sign in">
    <Switch
      checked={settings.launchAtLogin}
      onCheckedChange={(on: boolean) =>
        void changeSetting("launchAtLogin", on, () => (on ? enable() : disable()))}
    />
  </Row>
  <Row title="When Zeytun opens" hint={OPEN_AS.find((option) => option.value === settings.openAs)?.hint}>
    <Pick
      label="When Zeytun opens"
      value={settings.openAs}
      options={OPEN_AS}
      onpick={(value) => void changeSetting("openAs", value)}
    />
  </Row>
  <Row
    label
    title="Keep running when the window is closed"
    hint={platform === "macos" ? "Zeytun stays in the menu bar." : "Zeytun stays in the tray."}
  >
    <Switch
      checked={settings.hideOnClose}
      onCheckedChange={(on: boolean) =>
        void changeSetting("hideOnClose", on, () => coreSetHideOnClose(on))}
    />
  </Row>
</Section>

<Section title="Look and sound">
  <Row title="Theme">
    <Tabs.Root
      value={themePreference.value}
      onValueChange={(value) => themePreference.set(value as Theme)}
    >
      <Tabs.List class="h-8.5!" aria-label="Theme">
        {#each THEMES as theme (theme.value)}
          <Tabs.Trigger value={theme.value} class="px-3 text-xs">{theme.label}</Tabs.Trigger>
        {/each}
      </Tabs.List>
    </Tabs.Root>
  </Row>
  <Row label title="Sounds" hint="When Zeytun turns on or off, and when something fails.">
    <Switch
      checked={settings.soundsEnabled}
      onCheckedChange={(on: boolean) => {
        void changeSetting("soundsEnabled", on);
        if (on) playSound("success", { force: true });
      }}
    />
  </Row>
</Section>

<Section
  title="Pet"
  hint="Sits on the box under the power button. Click it, or pick it up and let go anywhere: it flies back on its own."
>
  <PetPicker />
</Section>

<Section title="Logs">
  <Row title="Detail" hint="More detail helps when something goes wrong.">
    <Pick label="Detail" value={detail} options={DETAIL} onpick={setDetail} />
  </Row>
</Section>
