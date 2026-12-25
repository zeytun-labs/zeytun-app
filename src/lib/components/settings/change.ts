// Every control in Settings applies as soon as it changes. If that fails, it
// goes back to what is really in use and says so.

import { settingsStore, type Settings } from "$lib/stores/settings.svelte";
import { appToast } from "$lib/toast";

export async function changeSetting<K extends keyof Settings>(
  key: K,
  value: Settings[K],
  apply?: () => Promise<unknown>,
): Promise<boolean> {
  const before = settingsStore.settings[key];
  if (before === value) return true;
  settingsStore.settings[key] = value;
  try {
    await apply?.();
  } catch (error) {
    // Unless it was changed again while this was on its way.
    if (settingsStore.settings[key] === value) settingsStore.settings[key] = before;
    console.error(`settings: changing ${key} failed`, error);
    appToast.error(error, { title: "Couldn't change this setting" });
    return false;
  }
  settingsStore.save();
  return true;
}
