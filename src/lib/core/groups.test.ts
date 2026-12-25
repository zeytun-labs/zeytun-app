import { expect, test } from "vitest";
import { draftOf, GROUP_WAYS, policyFields, rulesUsing, sharePercents, wayOf } from "./groups";
import type { CoreProfile, ProxyPolicy } from "./types";

const policy = (over: Partial<ProxyPolicy>): ProxyPolicy => ({ tag: "g", name: "G", ...over });

test("every way except servers in a row survives saving and reading back", () => {
  for (const { id } of GROUP_WAYS.filter((w) => w.id !== "row")) {
    const fields = policyFields({ name: "G", way: id, members: ["a"], weights: {}, toleranceMs: null });
    expect(wayOf(policy(fields as Partial<ProxyPolicy>))).toBe(id);
  }
});

test("a changed tolerance is sent for the fastest group", () => {
  const draft = { ...draftOf(policy({ kind: "urltest", members: ["a"], tolerance_ms: 50 })), toleranceMs: 100 };
  expect(policyFields(draft).tolerance_ms).toBe(100);
});

test("weights follow the members, and a new member counts as 1", () => {
  const draft = draftOf(policy({ kind: "balancer", strategy: "weighted", members: ["a", "b"], weights: [5, 3] }));
  draft.members = ["b", "c", "a"];
  expect(policyFields(draft).weights).toEqual([3, 1, 5]);
});

test("percentages add up to 100", () => {
  expect(sharePercents([5, 3, 2])).toEqual([50, 30, 20]);
  expect(sharePercents([1, 1, 1]).reduce((a, b) => a + b)).toBe(100);
  expect(sharePercents([])).toEqual([]);
});

test("counts normal, temporary and session rules", () => {
  const rule = (outbound: string) => ({ outbound });
  const profile = { rules: [rule("g"), rule("x")], temp_rules: [rule("g")], session_rules: [rule("g")] };
  expect(rulesUsing(profile as unknown as CoreProfile, "g")).toBe(3);
  expect(rulesUsing(null, "g")).toBe(0);
});
