import { createActionQueue } from "$lib/composables/action-queue";
import { RowPicking, type RowId } from "$lib/composables/row-picking.svelte";
import {
  corePromoteTempRule,
  coreRetryRulesets,
  coreUpdateRules,
  coreUpdateRulesets,
  coreUpdateTempRules,
} from "$lib/core/api";
import { nextRuleId, ruleLook, setName, type RuleMatch } from "$lib/core/rules";
import type { Rule, RuleSet, TempRule } from "$lib/core/types";
import { restoreRemoved, withFreshId } from "$lib/core/undo-delete";
import { notificationStore } from "$lib/stores/notifications.svelte";
import { profileStore } from "$lib/stores/profile.svelte";
import { appToast } from "$lib/toast";
import { describeDeleted, offerUndo } from "$lib/undo";

export type RulesTab = "rules" | "temp" | "rulesets";
export type { RowId };

/** What the right side shows. Ids, never copies of the data. */
export type Panel =
  | { kind: "open"; id: RowId }
  | { kind: "edit"; id: RowId }
  | { kind: "new"; match?: RuleMatch; outbound?: string };

/** One row of any of the three lists. */
export type Item =
  | { list: "rules"; id: number; name: string; rule: Rule }
  | { list: "temp"; id: number; name: string; rule: TempRule }
  | { list: "rulesets"; id: string; name: string; set: RuleSet };

type Change = { enabled?: boolean; outbound?: string };

/** State and actions shared by the Rules page and its panels. */
class RulesView extends RowPicking {
  tab = $state<RulesTab>("rules");
  panel = $state<Panel | null>(null);
  busy = $state(false);
  /** The rule that decides what was asked; its row stands out. */
  answer = $state<number | null>(null);
  #writes = createActionQueue(() => profileStore.profile?.id);

  get rules(): Rule[] {
    return (profileStore.profile?.rules ?? []).filter((rule) => rule.kind !== "FINAL");
  }
  get last(): Rule | undefined {
    return profileStore.profile?.rules.find((rule) => rule.kind === "FINAL");
  }
  /** Session rules are checked in the same list, after the timed ones. */
  get temp(): TempRule[] {
    const profile = profileStore.profile;
    return [...(profile?.temp_rules ?? []), ...(profile?.session_rules ?? [])];
  }
  get sets(): RuleSet[] {
    return profileStore.profile?.rule_sets ?? [];
  }

  items: Item[] = $derived.by(() => {
    if (this.tab === "rulesets") {
      return this.sets.map((set) => ({ list: "rulesets", id: set.id, name: setName(set), set }));
    }
    if (this.tab === "temp") {
      return this.temp.map((rule) => ({ list: "temp", id: rule.id, name: ruleLook(rule).name, rule }));
    }
    return this.rules.map((rule) => ({ list: "rules", id: rule.id, name: ruleLook(rule).name, rule }));
  });
  chosen: Item[] = $derived.by(() => {
    const ids = new Set(this.picked);
    return this.items.filter((item) => ids.has(item.id));
  });

  open(tab: RulesTab, panel: Panel | null = null) {
    this.tab = tab;
    this.panel = panel;
    this.stopPicking();
  }

  #handed: { tab: RulesTab; panel: Panel | null } | null = null;
  /** Another page asks for something here; the Rules page shows it when it opens. */
  hand(tab: RulesTab, panel: Panel | null) {
    this.#handed = { tab, panel };
  }
  take() {
    const handed = this.#handed;
    this.#handed = null;
    return handed;
  }

  protected get openId(): RowId | null {
    return this.panel && "id" in this.panel ? this.panel.id : null;
  }
  protected openRow(id: RowId) {
    this.panel = { kind: "open", id };
  }

  // ---- Saving. Every change reads the list when its turn comes. ----

  /** True when it was saved. The screen follows at once and is put right after. */
  async #save(title: string, change: () => Promise<unknown>): Promise<boolean> {
    try {
      await this.#writes.run(async () => {
        try {
          await change();
        } finally {
          await profileStore.refresh();
        }
      });
      return true;
    } catch (error) {
      appToast.error(error, { title });
      return false;
    }
  }

  async #saveRules(next: (rules: Rule[]) => Rule[]) {
    const profile = profileStore.profile;
    if (!profile) throw new Error("No profile is open.");
    const rules = $state.snapshot(next(profile.rules)) as Rule[];
    profile.rules = rules;
    await coreUpdateRules(rules);
  }

  async #saveTemp(next: (rules: TempRule[]) => TempRule[]) {
    const profile = profileStore.profile;
    if (!profile) throw new Error("No profile is open.");
    const rules = $state.snapshot(next(this.temp)) as TempRule[];
    profile.temp_rules = rules.filter((rule) => !rule.session);
    profile.session_rules = rules.filter((rule) => rule.session);
    await coreUpdateTempRules(rules);
  }

  async #saveSets(next: (sets: RuleSet[]) => RuleSet[]) {
    const profile = profileStore.profile;
    if (!profile) throw new Error("No profile is open.");
    const sets = $state.snapshot(next(this.sets)) as RuleSet[];
    profile.rule_sets = sets;
    await coreUpdateRulesets(sets);
  }

  /** Runs one form at a time, so a second click can't add a thing twice. */
  async run(action: () => Promise<boolean>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    try {
      return await action();
    } finally {
      this.busy = false;
    }
  }

  addRule(rule: Omit<Rule, "id">) {
    return this.run(async () => {
      let id = 0;
      const saved = await this.#save("Couldn't add the rule", () =>
        this.#saveRules((rules) => {
          id = nextRuleId(rules);
          return [{ ...rule, id }, ...rules];
        }),
      );
      if (saved) this.open("rules", { kind: "open", id });
      return saved;
    });
  }

  addTemp(rule: Omit<TempRule, "id">) {
    return this.run(async () => {
      let id = 0;
      const saved = await this.#save("Couldn't add the rule", () =>
        this.#saveTemp((rules) => {
          id = nextRuleId(rules);
          return [{ ...rule, id }, ...rules];
        }),
      );
      if (saved) this.open("temp", { kind: "open", id });
      return saved;
    });
  }

  patchRule(id: number, patch: Partial<Rule>) {
    return this.#save("Couldn't change the rule", () =>
      this.#saveRules((rules) => rules.map((rule) => (rule.id === id ? { ...rule, ...patch } : rule))),
    );
  }

  patchTemp(id: number, patch: Partial<TempRule>) {
    return this.#save("Couldn't change the rule", () =>
      this.#saveTemp((rules) => rules.map((rule) => (rule.id === id ? { ...rule, ...patch } : rule))),
    );
  }

  patchSet(id: string, patch: Partial<RuleSet>) {
    return this.#save("Couldn't change the rule set", () =>
      this.#saveSets((sets) => sets.map((set) => (set.id === id ? { ...set, ...patch } : set))),
    );
  }

  addSet(set: Omit<RuleSet, "id" | "tag">) {
    return this.run(async () => {
      const id = crypto.randomUUID();
      const tag = `ruleset-${id.replaceAll("-", "").slice(0, 8)}`;
      const saved = await this.#save("Couldn't add the rule set", () =>
        this.#saveSets((sets) => [...sets, { ...set, id, tag }]),
      );
      if (saved) this.open("rulesets", { kind: "open", id });
      return saved;
    });
  }

  /** Change several rows of the open tab together. */
  change(ids: RowId[], { enabled, outbound }: Change) {
    const wanted = new Set(ids);
    const on = enabled === undefined ? {} : { enabled };
    const to = outbound === undefined ? {} : { outbound, orphaned: false };
    if (this.tab === "rulesets") {
      const action = outbound === undefined ? {} : { action: outbound };
      return this.#save("Couldn't change it", () =>
        this.#saveSets((sets) => sets.map((set) => (wanted.has(set.id) ? { ...set, ...on, ...action } : set))),
      );
    }
    const apply = <T extends Rule>(rules: T[]) =>
      rules.map((rule) => (wanted.has(rule.id) ? { ...rule, ...on, ...to } : rule));
    return this.tab === "temp"
      ? this.#save("Couldn't change it", () => this.#saveTemp(apply))
      : this.#save("Couldn't change it", () => this.#saveRules(apply));
  }

  /** Save a new order. Rows that appeared since the drag began stay on top. */
  reorder(ids: RowId[]) {
    const place = new Map(ids.map((id, i) => [id, i]));
    const sort = <T extends { id: RowId }>(list: T[]): T[] =>
      [...list].sort((a, b) => (place.get(a.id) ?? -1) - (place.get(b.id) ?? -1));
    if (this.tab === "rulesets") return this.#save("Couldn't move it", () => this.#saveSets(sort));
    if (this.tab === "temp") return this.#save("Couldn't move it", () => this.#saveTemp(sort));
    return this.#save("Couldn't move it", () =>
      this.#saveRules((rules) => [
        ...sort(rules.filter((rule) => rule.kind !== "FINAL")),
        ...rules.filter((rule) => rule.kind === "FINAL"),
      ]),
    );
  }

  toTop(ids: RowId[]) {
    const all = this.items.map((item) => item.id);
    return this.reorder([...all.filter((id) => ids.includes(id)), ...all.filter((id) => !ids.includes(id))]);
  }

  async delete(ids: RowId[]) {
    const { tab } = this;
    const gone = this.items.filter((item) => ids.includes(item.id));
    if (gone.length === 0) return;
    const keys = new Set(gone.map((item) => item.id));
    const profileId = profileStore.profile?.id;
    let undo: () => Promise<void>;
    // The page may be gone by the time Undo is pressed, so it reads the store.
    const saved = await this.#save("Couldn't delete it", async () => {
      if (tab === "rulesets") {
        const before = $state.snapshot(this.sets) as RuleSet[];
        undo = () => this.#saveSets((now) => restoreRemoved(now, before, keys, (set) => set.id as RowId));
        await this.#saveSets((sets) => sets.filter((set) => !keys.has(set.id)));
      } else if (tab === "temp") {
        const before = $state.snapshot(this.temp) as TempRule[];
        undo = () => this.#saveTemp((now) => restoreRemoved(now, before, keys, (rule) => rule.id as RowId, withFreshId));
        await this.#saveTemp((rules) => rules.filter((rule) => !keys.has(rule.id)));
      } else {
        const before = $state.snapshot(profileStore.profile?.rules ?? []) as Rule[];
        undo = () => this.#saveRules((now) => restoreRemoved(now, before, keys, (rule) => rule.id as RowId, withFreshId));
        await this.#saveRules((rules) => rules.filter((rule) => !keys.has(rule.id)));
      }
    });
    if (!saved) return;
    if (this.tab === tab) this.open(tab);
    offerUndo({
      what: describeDeleted(gone.map((item) => item.name), tab === "rulesets" ? "rule sets" : "rules"),
      profileId,
      undo: () =>
        this.#writes.run(async () => {
          await undo();
          await profileStore.refresh();
        }),
    });
  }

  /** A temporary rule that turned out to be needed for good. */
  keepAlways(rule: TempRule) {
    return this.run(async () => {
      const saved = await this.#save("Couldn't keep the rule", () => corePromoteTempRule(rule.id));
      if (saved) {
        const same = this.rules.find(
          (item) => item.kind === rule.kind && item.value === rule.value && item.outbound === rule.outbound,
        );
        this.open("rules", same ? { kind: "open", id: same.id } : null);
      }
      return saved;
    });
  }

  /** Every rule set that comes from a link downloads the same way after this. */
  retrySets(through: string) {
    return this.run(() =>
      this.#save("Couldn't download them", async () => {
        notificationStore.markRemoteDownloading(
          this.sets.filter((set) => set.type === "remote" && set.enabled).map((set) => set.tag),
        );
        await coreRetryRulesets(through);
      }),
    );
  }
}

export const rulesView = new RulesView();
