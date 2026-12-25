import {
  coreDeletePolicy,
  coreDeleteProxy,
  coreDeleteUndo,
  coreProxyExportLink,
  coreSelectPolicyMember,
} from "$lib/core/api";
import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
import { countOf } from "$lib/core/server-view";
import type { OutboundDeleteOutcome, SubscriptionSource } from "$lib/core/types";
import { describeDeleteChanges } from "$lib/core/undo-delete";
import { profileStore } from "$lib/stores/profile.svelte";
import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
import { latencyStore } from "$lib/stores/latency.svelte";
import { appToast } from "$lib/toast";
import { offerUndo } from "$lib/undo";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";

export type ServersTab = "groups" | "servers" | "subscriptions";

/** What the right side shows. Tags and ids, never copies of the data. */
export type Panel =
  | { kind: "group"; tag: string }
  | { kind: "group-new" }
  | { kind: "group-edit"; tag: string }
  | { kind: "server"; tag: string }
  | { kind: "server-add"; text?: string }
  | { kind: "server-new" }
  | { kind: "server-edit"; tag: string }
  | { kind: "server-copy"; tag: string }
  | { kind: "server-share"; tag: string }
  | { kind: "subscription"; id: string }
  | { kind: "subscription-add"; url?: string }
  | { kind: "subscription-edit"; id: string }
  | { kind: "subscription-changes"; id: string }
  | { kind: "subscription-share"; id: string }
  | { kind: "subscription-delete"; id: string };

/** State and actions shared by the Servers page and its panels. */
class ServersView {
  tab = $state<ServersTab>("groups");
  panel = $state<Panel | null>(null);
  busy = $state(false);
  /** Subscription id, "manual", or null for all. */
  filter = $state<string | null>(null);

  open(tab: ServersTab, panel: Panel | null = null) {
    this.tab = tab;
    this.panel = panel;
  }

  /** Runs one change at a time; true when it worked. */
  async run(title: string, action: () => Promise<void>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    try {
      await action();
      return true;
    } catch (error) {
      appToast.error(error, { title });
      return false;
    } finally {
      this.busy = false;
    }
  }

  /** Use a server or group: for everything, or inside one group. */
  use(tag: string, group: string = DEFAULT_POLICY_TAG) {
    return this.run(
      // The running core only knows what it was started with.
      profileStore.pendingRestart && profileStore.isRunning
        ? "Restart to apply your changes first"
        : "Couldn't change the server",
      async () => {
        await coreSelectPolicyMember(group, tag);
        await profileStore.refresh();
      },
    );
  }

  deleteServer(tag: string, name: string) {
    return this.#deleteOutbound(name, () => coreDeleteProxy(tag));
  }

  deleteGroup(tag: string, name: string) {
    return this.#deleteOutbound(name, () => coreDeletePolicy(tag));
  }

  #deleteOutbound(name: string, remove: () => Promise<OutboundDeleteOutcome>) {
    return this.run("Couldn't delete it", async () => {
      const outcome = await remove();
      this.panel = null;
      await profileStore.refresh();
      offerUndo({
        what: `"${name}"`,
        description: describeDeleteChanges(outcome.changes),
        undo: async () => {
          await coreDeleteUndo(outcome.undo_token);
          await profileStore.refresh();
        },
      });
    });
  }

  async test(tag: string) {
    const proxy = profileStore.proxies.find((item) => item.tag === tag);
    if (!proxy) return;
    const error = await latencyStore.runUrlTestSingle(proxy);
    if (error) appToast.error(error, { title: "Couldn't test it" });
  }

  async testAll() {
    const error = await latencyStore.runUrlTestAll(profileStore.proxies);
    if (error) appToast.error(error, { title: "Couldn't test all of them" });
  }

  async copyServerLink(tag: string) {
    try {
      await writeText(await coreProxyExportLink(tag));
      appToast.success("Link copied");
    } catch (error) {
      appToast.error(error, { title: "Couldn't copy the link" });
    }
  }

  async copyText(text: string) {
    try {
      await writeText(text);
      appToast.success("Link copied");
    } catch (error) {
      appToast.error(error, { title: "Couldn't copy the link" });
    }
  }

  async updateSubscription(source: Pick<SubscriptionSource, "id" | "settings">) {
    if (subscriptionsStore.isRefreshing(source.id)) return;
    const name = source.settings.name;
    try {
      const { status, summary } = await subscriptionsStore.refresh(source.id);
      if (status === "accepted") {
        const added = summary?.proxies_added ?? 0;
        const removed = summary?.proxies_removed ?? 0;
        appToast.success(`${name} is up to date`, {
          description:
            added || removed
              ? `${countOf(added, "server")} added, ${removed} removed`
              : "Same servers as before",
        });
      } else if (status === "failed") {
        appToast.error(summary?.errors.join("; ") || "The provider did not answer.", {
          title: `Couldn't update ${name}`,
        });
      }
    } catch (error) {
      appToast.error(error, { title: `Couldn't update ${name}` });
    }
  }

  async updateAllSubscriptions() {
    try {
      const results = await subscriptionsStore.refreshAll();
      const failed = results.filter((item) => item.status === "failed").length;
      if (failed > 0) {
        appToast.warning(`${countOf(failed, "subscription")} could not be updated`);
      } else {
        appToast.success("All subscriptions are up to date");
      }
    } catch (error) {
      appToast.error(error, { title: "Couldn't update them" });
    }
  }
}

export const serversView = new ServersView();
