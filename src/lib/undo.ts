import { toast } from "svelte-sonner";
import { errorMessage } from "$lib/errors";
import { profileStore } from "$lib/stores/profile.svelte";

export const UNDO_DURATION_MS = 10_000;

/** Say what was deleted and offer to bring it back for a few seconds. */
export function offerUndo(options: {
  what: string;
  description?: string;
  /** Profile the items came from; restoring into another one is refused. */
  profileId?: string;
  undo: () => Promise<void>;
}) {
  const { what, description, profileId, undo } = options;
  // The click handler can fire again while the first restore is running.
  let used = false;
  toast.success(`Deleted ${what}`, {
    description,
    duration: UNDO_DURATION_MS,
    action: {
      label: "Undo",
      onClick: async () => {
        if (used) return;
        used = true;
        try {
          if (profileId && profileStore.profile?.id !== profileId) {
            throw new Error("Switch back to the profile it was deleted from first.");
          }
          await undo();
          toast.success(`Restored ${what}`);
        } catch (error) {
          toast.error(`Couldn't undo: ${errorMessage(error)}`);
        }
      },
    },
  });
}

/** `"example.com"` for one item, `3 rules` for several. */
export function describeDeleted(names: string[], plural: string): string {
  return names.length === 1 ? `"${names[0]}"` : `${names.length} ${plural}`;
}
