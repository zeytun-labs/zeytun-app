import { DEFAULT_POLICY_TAG } from "./constants";
import type {
  BalancerStrategy,
  CoreProfile,
  ProxyPolicy,
  ProxyPolicyType,
} from "./types";

/** How a group chooses its server, in the app's own words. */
export type GroupWay =
  | "pick"
  | "fastest"
  | "failover"
  | "even"
  | "share"
  | "website"
  | "while"
  | "least"
  | "row";

export type GroupWayInfo = {
  id: GroupWay;
  label: string;
  hint: string;
  advanced: boolean;
};

/** "row" is not a policy in the core: it is saved as a server of type chain. */
export const GROUP_WAYS: readonly GroupWayInfo[] = [
  { id: "pick", label: "You pick", hint: "Stays on the server you choose", advanced: false },
  { id: "fastest", label: "Fastest", hint: "Moves to the quickest server by itself", advanced: false },
  { id: "failover", label: "First that works", hint: "Uses the next one when a server stops", advanced: false },
  { id: "even", label: "Shared evenly", hint: "Takes turns between all of them", advanced: false },
  { id: "share", label: "By share", hint: "You set how much each server gets", advanced: true },
  { id: "website", label: "Same server per website", hint: "A website always gets the same server", advanced: true },
  { id: "while", label: "Same server for a while", hint: "Keeps a website on one server for 10 minutes", advanced: true },
  { id: "least", label: "Least busy", hint: "Uses the server with the fewest connections", advanced: true },
  { id: "row", label: "Servers in a row", hint: "Goes through one server, then another", advanced: true },
];

export const wayInfo = (way: GroupWay): GroupWayInfo =>
  GROUP_WAYS.find((item) => item.id === way) ?? GROUP_WAYS[0];

const STRATEGIES: Partial<Record<GroupWay, BalancerStrategy>> = {
  failover: "failover",
  even: "round-robin",
  share: "weighted",
  website: "consistent-hashing",
  while: "sticky-sessions",
  least: "least-connections",
};

export function wayOf(policy: Pick<ProxyPolicy, "kind" | "strategy">): GroupWay {
  const kind = policy.kind ?? "selector";
  if (kind === "selector") return "pick";
  if (kind === "urltest") return "fastest";
  const match = Object.entries(STRATEGIES).find(([, s]) => s === policy.strategy);
  return (match?.[0] as GroupWay | undefined) ?? "even";
}

export type GroupDraft = {
  name: string;
  way: GroupWay;
  members: string[];
  /** Only used by "share"; a missing entry counts as 1. */
  weights: Record<string, number>;
  toleranceMs: number | null;
};

export const DEFAULT_TOLERANCE_MS = 50;

/** Ways whose choice depends on how fast each server answers. */
export const usesTolerance = (way: GroupWay) =>
  way === "fastest" || way === "even" || way === "website" || way === "while";

export function draftOf(policy: ProxyPolicy): GroupDraft {
  const members = policy.members ?? [];
  const weights: Record<string, number> = {};
  if (policy.weights?.length === members.length) {
    members.forEach((tag, i) => (weights[tag] = policy.weights![i]));
  }
  return {
    name: policy.name,
    way: wayOf(policy),
    members: [...members],
    weights,
    toleranceMs: policy.tolerance_ms ?? null,
  };
}

/** What the create and update commands take. Not for "row". */
export function policyFields(draft: GroupDraft) {
  const kind: ProxyPolicyType =
    draft.way === "pick" ? "selector" : draft.way === "fastest" ? "urltest" : "balancer";
  return {
    name: draft.name.trim(),
    kind,
    members: draft.members,
    // Kept for balancers too, so opening and saving one never drops its value.
    tolerance_ms: kind === "selector" ? null : draft.toleranceMs,
    strategy: STRATEGIES[draft.way] ?? null,
    weights:
      draft.way === "share" ? draft.members.map((tag) => draft.weights[tag] ?? 1) : null,
  };
}

/** Whole percentages that add up to 100. */
export function sharePercents(weights: number[]): number[] {
  const total = weights.reduce((sum, w) => sum + w, 0);
  if (total <= 0) return weights.map(() => 0);
  const exact = weights.map((w) => (w / total) * 100);
  const result = exact.map(Math.floor);
  let left = 100 - result.reduce((sum, p) => sum + p, 0);
  const byRemainder = exact
    .map((value, i) => ({ i, rest: value - result[i] }))
    .sort((a, b) => b.rest - a.rest);
  for (const { i } of byRemainder) {
    if (left-- <= 0) break;
    result[i]++;
  }
  return result;
}

/** How many rules send something to this group or server. */
export function rulesUsing(profile: CoreProfile | null, tag: string): number {
  if (!profile) return 0;
  return [...profile.rules, ...(profile.temp_rules ?? []), ...(profile.session_rules ?? [])].filter(
    (rule) => rule.outbound === tag,
  ).length;
}

/** The backend calls the built-in group ROOT_POLICY; people see "Main group". */
export const groupName = (policy: Pick<ProxyPolicy, "tag" | "name">) =>
  policy.tag === DEFAULT_POLICY_TAG ? "Main group" : policy.name || policy.tag;
