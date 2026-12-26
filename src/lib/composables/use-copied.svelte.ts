import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { appToast } from "$lib/toast";

/**
 * "Copied" state for a copy button: copy, flip `copied` on for a moment, then
 * back. Success is shown by the button itself (see CopyMark), so only a
 * failure raises a toast.
 */
export function useCopied(duration = 1600) {
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function flash() {
    copied = true;
    clearTimeout(timer);
    timer = setTimeout(() => (copied = false), duration);
  }

  /** Copy `text` (or what the function returns). Resolves `true` on success. */
  async function copy(text: string | (() => string | Promise<string>), failure = "Couldn't copy it") {
    try {
      await writeText(typeof text === "function" ? await text() : text);
      flash();
      return true;
    } catch (error) {
      appToast.error(error, { title: failure });
      return false;
    }
  }

  return {
    get copied() {
      return copied;
    },
    flash,
    copy,
  };
}
