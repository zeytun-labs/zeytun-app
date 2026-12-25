import { DEFAULT_POLICY_TAG } from "$lib/core/constants";
import { currentServer } from "$lib/core/current-server";
import { groupName, wayInfo, wayOf } from "$lib/core/groups";
import type { Proxy } from "$lib/core/types";
import { latencyStore } from "$lib/stores/latency.svelte";
import { profileStore } from "$lib/stores/profile.svelte";

/** Name of what a rule sends to. Reads the store, so it follows renames. */
export function placeName(tag: string): string {
  if (tag === "direct") return "Direct";
  if (tag === "block") return "Blocked";
  const profile = profileStore.profile;
  const policy = profile?.policies.find((item) => item.tag === tag);
  if (policy) return groupName(policy);
  return profile?.proxies.find((item) => item.tag === tag)?.title ?? "Missing server";
}

/** The server traffic to this place leaves through right now, if known. */
const serverOf = (tag: string, live: Record<string, string>): Proxy | null =>
  currentServer(profileStore.profile, live, tag)?.proxy ?? null;

export function placeHint(tag: string, live: Record<string, string>): string {
  if (tag === "direct") return "Without the server";
  if (tag === "block") return "No connection";
  const server = serverOf(tag, live);
  if (!server) {
    const group = profileStore.profile?.policies.find((policy) => policy.tag === tag);
    return group ? wayInfo(wayOf(group)).label : "";
  }
  const ms = latencyStore.getLatencyMs(server);
  const isServer = server.tag === tag;
  return [isServer ? "" : server.title, ms ? `${ms} ms` : ""].filter(Boolean).join(", ") || "One server";
}

/** Every group, the main one first. */
export function groupTags(): string[] {
  const tags = (profileStore.profile?.policies ?? []).map((policy) => policy.tag);
  return [DEFAULT_POLICY_TAG, ...tags.filter((tag) => tag !== DEFAULT_POLICY_TAG)];
}
