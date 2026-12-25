import type { DeletePlanItem } from "./types";

/**
 * Put deleted items back into the list as it is *now*, so edits made between
 * the delete and the Undo survive. Each item returns to its old place: right
 * after the closest item that preceded it and is still there.
 *
 * `rekey` gives an item a new id when something created since took its old one;
 * without it such an item is treated as already present.
 */
export function restoreRemoved<T, K>(
  current: readonly T[],
  before: readonly T[],
  removed: ReadonlySet<K>,
  keyOf: (item: T) => K,
  rekey?: (item: T, list: readonly T[]) => T,
): T[] {
  const list = [...current];
  // Where each earlier item lives now; a rekeyed one keeps its place by object.
  const placed = new Map<K, T>();
  for (const item of current) placed.set(keyOf(item), item);
  before.forEach((original, index) => {
    const key = keyOf(original);
    if (!removed.has(key)) return;
    let item = original;
    if (list.some((other) => keyOf(other) === key)) {
      if (!rekey) return;
      item = rekey(original, list);
    }
    let at = 0;
    for (let i = index - 1; i >= 0; i--) {
      const anchor = placed.get(keyOf(before[i]));
      const position = anchor === undefined ? -1 : list.indexOf(anchor);
      if (position >= 0) {
        at = position + 1;
        break;
      }
    }
    list.splice(at, 0, item);
    placed.set(key, item);
  });
  return list;
}

/** New numeric id for a rule whose old one was reused. */
export function withFreshId<T extends { id: number }>(item: T, list: readonly T[]): T {
  return { ...item, id: Math.max(0, ...list.map((other) => other.id)) + 1 };
}

const plural = (count: number, one: string, many = `${one}s`) =>
  `${count} ${count === 1 ? one : many}`;

/** One line on what else a proxy or policy delete changed, or undefined. */
export function describeDeleteChanges(changes: readonly DeletePlanItem[]): string | undefined {
  const isRule = (c: DeletePlanItem) =>
    c.kind === "route" || c.kind === "final" || c.kind === "temp_rule" || c.kind === "session_rule";
  const moved = changes.filter((c) => c.action.type === "replace");
  const rules = moved.filter(isRule).length;
  const others = moved.length - rules;
  const deleted = changes.filter((c) => c.action.type === "delete").map((c) => c.owner_label);
  const removed = changes.filter((c) => c.action.type === "remove").map((c) => c.owner_label);
  const parts = [
    rules && `${plural(rules, "rule")} now ${rules === 1 ? "uses" : "use"} Global Proxy`,
    others && `${plural(others, "rule set")} now ${others === 1 ? "uses" : "use"} Global Proxy`,
    deleted.length && `Also deleted: ${deleted.join(", ")}`,
    removed.length && `Removed from: ${removed.join(", ")}`,
  ].filter(Boolean);
  return parts.length ? parts.join(". ") : undefined;
}
