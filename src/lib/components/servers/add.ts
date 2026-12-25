import { coreProxyImportLink, coreUpdatePolicy, coreUpdateProxy } from "$lib/core/api";
import { draftOf, policyFields } from "$lib/core/groups";
import type { readPasted } from "$lib/core/server-view";
import { errorMessage } from "$lib/errors";
import { profileStore } from "$lib/stores/profile.svelte";
import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
import { serversView } from "./view.svelte";

type Pasted = ReturnType<typeof readPasted>["items"];

export type Added = {
  servers: string[];
  subscriptions: string[];
  /** How many links did not work, and why the last one did not. */
  failed: number;
  problem: string;
};

/** Adds pasted links one by one; one that fails does not stop the others. */
export async function addPasted(
  items: Pasted,
  { name = "", group = "" }: { name?: string; group?: string } = {},
): Promise<Added> {
  const added: Added = { servers: [], subscriptions: [], failed: 0, problem: "" };
  await serversView.run("Couldn't add it", async () => {
    for (const item of items) {
      const itemName = (items.length === 1 ? name.trim() : "") || item.name;
      try {
        if (item.kind === "subscription") {
          const created = await subscriptionsStore.create({
            name: itemName,
            url: item.url,
            enabled: true,
            auto_update: true,
            update_interval_hours: 24,
          });
          added.subscriptions.push(created.id);
        } else {
          const created = await coreProxyImportLink(item.link);
          added.servers.push(created.tag);
          if (items.length === 1 && itemName !== created.title) {
            await coreUpdateProxy({ tag: created.tag, title: itemName });
          }
        }
      } catch (error) {
        added.failed += 1;
        added.problem = errorMessage(error);
      }
    }
    const target = group && profileStore.profile?.policies.find((policy) => policy.tag === group);
    if (target && added.servers.length > 0) {
      const draft = draftOf(target);
      draft.members.push(...added.servers);
      await coreUpdatePolicy({ tag: group, ...policyFields(draft) });
    }
    await profileStore.refresh();
  });
  return added;
}
