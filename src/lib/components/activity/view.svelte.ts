import { listen } from "@tauri-apps/api/event";
import { goto } from "$app/navigation";
import { rulesView } from "$lib/components/rules/view.svelte";
import {
  coreCloseConnections,
  coreInspectorClear,
  coreInspectorSetActive,
  coreInspectorSnapshot,
} from "$lib/core/api";
import { emptyRecent, mergeRecent, splitKinds, type ConnKind, type RecentState } from "$lib/core/connections";
import { appMatch, type RuleMatch } from "$lib/core/rules";
import type { ConnDto, InspectorSnapshot } from "$lib/core/types";
import { platform } from "$lib/platform";
import { appToast } from "$lib/toast";
import type { UsagePeriod } from "$lib/usage";

export type ActivityTab = "apps" | "connections";
export type AppOrder = "used" | "speed";

/** State and actions shared by the Activity page, its lists and panels. */
class ActivityView {
  tab = $state<ActivityTab>("apps");
  query = $state("");

  period = $state<UsagePeriod>("today");
  order = $state<AppOrder>("used");
  /** The app whose panel is open. */
  app = $state<string | null>(null);

  kind = $state<ConnKind>("open");
  /** Only this app's connections, by name. */
  only = $state<string | null>(null);
  connection = $state<string | null>(null);
  paused = $state(false);
  loaded = $state(false);

  // `$state.raw`: these are replaced on every push, so deep proxies over
  // ~1000 rows a second would be thrown away at once.
  #active = $state.raw<ConnDto[]>([]);
  #recent = $state.raw<RecentState>(emptyRecent);
  kinds = $derived(splitKinds(this.#active, this.#recent.rows));

  show(tab: ActivityTab) {
    this.tab = tab;
    this.query = "";
    this.only = null;
    this.paused = false;
  }

  showConnections(app: string) {
    this.show("connections");
    this.only = app;
    this.kind = "open";
    this.connection = null;
  }

  // ---- The live list ----

  #apply(push: InspectorSnapshot) {
    if (this.paused) return;
    const next = mergeRecent(this.#recent, push);
    if (!next) return void this.#pull();
    this.#active = push.active;
    this.#recent = next;
    this.loaded = true;
  }

  async #pull() {
    try {
      this.#apply(await coreInspectorSnapshot());
    } catch (error) {
      console.error("Failed to read connections:", error);
    }
  }

  togglePause() {
    this.paused = !this.paused;
    // What was missed meanwhile comes with a fresh copy.
    if (!this.paused) void this.#pull();
  }

  /**
   * Follow the connections until the returned function is called. The core only
   * sends them while someone looks: not on other pages, not in a hidden window.
   */
  follow(): () => void {
    let stopped = false;
    let unlisten: (() => void) | null = null;
    const onVisibility = () => {
      const visible = document.visibilityState === "visible";
      void coreInspectorSetActive(visible);
      if (visible) void this.#pull();
    };
    onVisibility();
    document.addEventListener("visibilitychange", onVisibility);
    void listen<InspectorSnapshot>("inspector-snapshot", (event) => this.#apply(event.payload)).then(
      (stop) => {
        if (stopped) stop();
        else unlisten = stop;
      },
    );
    return () => {
      stopped = true;
      unlisten?.();
      document.removeEventListener("visibilitychange", onVisibility);
      void coreInspectorSetActive(false);
    };
  }

  // ---- Actions ----

  async close(ids: string[]) {
    if (ids.length === 0) return;
    try {
      await coreCloseConnections(ids);
    } catch (error) {
      appToast.error(error, { title: ids.length === 1 ? "Couldn't close it" : "Couldn't close them" });
    }
  }

  /** Forget the ones that are over. Open ones stay. */
  async clear() {
    try {
      await coreInspectorClear();
      this.paused = false;
      await this.#pull();
    } catch (error) {
      appToast.error(error, { title: "Couldn't clear the list" });
    }
  }

  newRule(match: RuleMatch) {
    rulesView.hand("rules", { kind: "new", match });
    void goto("/rule");
  }
}

export const activityView = new ActivityView();

/**
 * The rule for an app, or null when we don't know enough to make one that
 * works. A Mac app's parts have other names than the app, so its path is needed.
 */
export function ruleForApp(name: string, path: string): RuleMatch | null {
  if (!name || (!path && (platform === "macos" || name === "System"))) return null;
  return appMatch({ name, path });
}
