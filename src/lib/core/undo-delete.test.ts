import { expect, test } from "vitest";
import type { DeletePlanItem } from "./types";
import { describeDeleteChanges, restoreRemoved, withFreshId } from "./undo-delete";

const rule = (id: number, value = `r${id}`) => ({ id, value });
const ids = (list: { id: number }[]) => list.map((r) => r.id);
const byId = (r: { id: number }) => r.id;

test("deleted items return to their old places", () => {
  const before = [1, 2, 3, 4, 5].map((id) => rule(id));
  const current = before.filter((r) => ![1, 3, 4].includes(r.id));
  expect(ids(restoreRemoved(current, before, new Set([1, 3, 4]), byId))).toEqual([1, 2, 3, 4, 5]);
});

test("edits made after the delete survive the undo", () => {
  const before = [rule(1), rule(2), rule(3)];
  const current = [rule(9, "new"), rule(3), rule(1, "edited")];
  const restored = restoreRemoved(current, before, new Set([2]), byId);
  expect(restored).toEqual([rule(9, "new"), rule(3), rule(1, "edited"), rule(2)]);
});

test("a rule created since with the same id is kept, and the old one gets a new id", () => {
  const before = [rule(1), rule(2)];
  const current = [rule(2, "created since"), rule(1)];
  const restored = restoreRemoved(current, before, new Set([2]), byId, withFreshId);
  expect(restored).toEqual([rule(2, "created since"), rule(1), rule(3, "r2")]);
});

test("restoring twice does not duplicate", () => {
  const before = [{ tag: "a" }, { tag: "b" }];
  const restored = restoreRemoved(before, before, new Set(["b"]), (s) => s.tag);
  expect(restored).toEqual(before);
});

test("the toast says what else a policy delete changed", () => {
  const change = (
    kind: DeletePlanItem["kind"],
    type: "replace" | "delete" | "remove",
    owner_label: string,
  ): DeletePlanItem => ({
    kind,
    owner: owner_label,
    owner_label,
    targets: [],
    options: [],
    overridden: false,
    action: type === "replace" ? { type, target: "root-policy" } : { type },
  });
  expect(describeDeleteChanges([])).toBeUndefined();
  expect(describeDeleteChanges([change("route", "replace", "a")])).toBe("1 rule now uses Global Proxy");
  expect(
    describeDeleteChanges([
      change("route", "replace", "a"),
      change("final", "replace", "Final rule"),
      change("ruleset_action", "replace", "ads"),
      change("proxy_chain", "delete", "Chain"),
      change("policy_member", "remove", "Auto"),
    ]),
  ).toBe("2 rules now use Global Proxy. 1 rule set now uses Global Proxy. Also deleted: Chain. Removed from: Auto");
});
