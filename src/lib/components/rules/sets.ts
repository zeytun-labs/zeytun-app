import { agoText } from "$lib/core/server-view";
import { setSource } from "$lib/core/rules";
import type { RuleSet } from "$lib/core/types";
import { notificationStore } from "$lib/stores/notifications.svelte";

export type SetState = { text: string; failed: boolean; working: boolean; reason: string | null };

/** What is known about a rule set's download. Local files have none. */
export function setState(set: RuleSet, now: number): SetState {
  const plain = { failed: false, working: false, reason: null };
  if (set.type !== "remote") return { ...plain, text: setSource(set) };
  const live = notificationStore.rulesetLive[set.tag];
  if (live?.status === "failed") {
    return { ...plain, failed: true, text: "Could not be downloaded", reason: live.error ?? null };
  }
  if (live?.status === "downloading") return { ...plain, working: true, text: "Downloading" };
  const ago = live ? agoText(live.ts_ms, now) : null;
  return { ...plain, text: ago ? `${setSource(set)}, checked ${ago}` : setSource(set) };
}
