import { coreProfileCounts } from "$lib/core/api";
import type { ProfileCounts } from "$lib/core/types";
import { countOf } from "$lib/core/server-view";
import { profileStore } from "$lib/stores/profile.svelte";
import { appToast } from "$lib/toast";

export type ProfileDialog =
  | { kind: "new" }
  | { kind: "edit"; id: string }
  | { kind: "export"; id: string }
  | { kind: "import" }
  | { kind: "delete"; id: string };

/** The profile dialogs. Opened from the profile menu and from Home. */
class ProfileDialogs {
  open = $state(false);
  /** Kept while closing, so the dialog does not go empty as it fades. */
  shown = $state.raw<ProfileDialog | null>(null);
  counts = $state.raw<Record<string, ProfileCounts>>({});

  show(dialog: ProfileDialog) {
    this.shown = dialog;
    this.open = true;
    void this.loadCounts();
  }

  close() {
    this.open = false;
  }

  async loadCounts() {
    try {
      this.counts = Object.fromEntries((await coreProfileCounts()).map((item) => [item.id, item]));
    } catch (error) {
      console.error("Failed to count what profiles have", error);
    }
  }

  /** "51 servers, 162 rules" */
  hint(id: string): string {
    const counts = this.counts[id];
    return counts ? `${countOf(counts.servers, "server")}, ${countOf(counts.rules, "rule")}` : "";
  }
}

export const profileDialogs = new ProfileDialogs();

export async function switchTo(id: string) {
  const name = profileStore.profiles.find((profile) => profile.id === id)?.name ?? "the profile";
  try {
    await profileStore.switchProfile(id);
  } catch (error) {
    appToast.error(error, { title: `Couldn't switch to ${name}` });
    return;
  }
  appToast.success(`Now using ${name}`, {
    // A profile is always opened in Direct, so nothing it routes surprises you.
    description:
      profileStore.outboundMode === "direct"
        ? "It starts in Direct. Pick By rules on Home to use its rules."
        : undefined,
  });
}
