import { toast, type ExternalToast } from "svelte-sonner";
import { errorMessage } from "$lib/errors";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";

export interface ToastOptions extends ExternalToast {
  copyable?: boolean;
}

export interface ErrorToastOptions extends ToastOptions {
  title?: string;
}

export const appToast = {
  success(message: string, options?: ToastOptions) {
    return toast.success(message, options);
  },

  error(errOrTitle: unknown, options?: ErrorToastOptions) {
    const rawMsg = errorMessage(errOrTitle);
    let title = options?.title;
    let description = options?.description;

    if (!title) {
      if (typeof errOrTitle === "string" && errOrTitle.length <= 60 && !description) {
        title = errOrTitle;
      } else {
        title = typeof errOrTitle === "string" && !description ? "Error" : "Operation failed";
        description = description || rawMsg;
      }
    } else if (!description && rawMsg && rawMsg !== title) {
      description = rawMsg;
    }

    const toastOpts: ExternalToast = { ...options, description };

    if (!toastOpts.action && (options?.copyable || (description && description.length > 40))) {
      return errorWithCopy(title, toastOpts, description ? `${title}: ${description}` : title);
    }

    return toast.error(title, toastOpts);
  },

  warning(message: string, options?: ToastOptions) {
    return toast.warning(message, options);
  },

  info(message: string, options?: ToastOptions) {
    return toast.info(message, options);
  },
};

/**
 * An error toast with a copy button that confirms in place: clicking it keeps
 * the toast open and turns the button into "Copied", instead of stacking a
 * second "Copied" toast on top.
 */
export function errorWithCopy(
  title: string,
  options: ExternalToast,
  text: string | (() => Promise<string>),
  label = "Copy",
) {
  const id = options.id ?? `copy-${Math.random().toString(36).slice(2)}`;
  const show = (copied: boolean) =>
    toast.error(title, {
      ...options,
      id,
      action: {
        label: copied ? "Copied" : label,
        onClick: async (event) => {
          // Sonner closes the toast after its action unless this is called.
          event.preventDefault();
          if (copied) return;
          try {
            await writeText(typeof text === "string" ? text : await text());
            show(true);
          } catch {
            show(false);
          }
        },
      },
    });
  return show(false);
}
