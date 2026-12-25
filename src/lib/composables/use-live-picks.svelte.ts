import { coreClashProxies } from "$lib/core/api";
import { profileStore } from "$lib/stores/profile.svelte";

/**
 * What each group is using right now. Automatic groups choose for themselves,
 * so only the running core knows. Call while a component is being set up.
 */
export function useLivePicks() {
  let live = $state<Record<string, string>>({});
  $effect(() => {
    if (!profileStore.isRunning) {
      live = {};
      return;
    }
    let cancelled = false;
    const read = async () => {
      try {
        const { proxies } = await coreClashProxies();
        if (cancelled) return;
        const next: Record<string, string> = {};
        for (const [tag, info] of Object.entries(proxies)) {
          const now = (info as { now?: unknown }).now;
          if (typeof now === "string" && now) next[tag] = now;
        }
        live = next;
      } catch {
        // Not ready yet; the next round tries again.
      }
    };
    void read();
    const timer = setInterval(read, 15_000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  });
  return {
    get live() {
      return live;
    },
  };
}
