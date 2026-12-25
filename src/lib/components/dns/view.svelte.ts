import { createActionQueue } from "$lib/composables/action-queue";
import { RowPicking, type RowId } from "$lib/composables/row-picking.svelte";
import { coreProfileUpdate } from "$lib/core/api";
import {
  dnsName,
  dnsRuleLook,
  dnsUses,
  hostNames,
  removeDnsServer,
  returnDnsServer,
  writeHostName,
  type HostName,
} from "$lib/core/dns";
import { LOCAL_DNS_SERVER_TAG, upsertDnsServer, type DnsServerDraft } from "$lib/core/dns-servers";
import { countOf } from "$lib/core/server-view";
import type { DnsConfig, DnsHostEntry, DnsRuleDto, DnsServer, RuleSet } from "$lib/core/types";
import { restoreRemoved } from "$lib/core/undo-delete";
import { profileStore } from "$lib/stores/profile.svelte";
import { appToast } from "$lib/toast";
import { describeDeleted, offerUndo } from "$lib/undo";

export type DnsTab = "servers" | "rules" | "hosts";
/** The row for names no rule matched. */
export const LAST = "everything-else";

/** What the right side shows; without one it is the lookup. */
export type Panel = { kind: "open" | "edit"; id: RowId } | { kind: "new" };

export type RuleItem = { list: "rules"; id: string; name: string; rule: DnsRuleDto };
export type HostItem = { list: "hosts"; id: string; name: string; host: HostName };
export type Item = RuleItem | HostItem;

/** State and actions shared by the DNS page and its panels. */
class DnsView extends RowPicking {
  tab = $state<DnsTab>("servers");
  panel = $state<Panel | null>(null);
  busy = $state(false);
  #writes = createActionQueue(() => profileStore.profile?.id);

  get dns(): DnsConfig {
    return profileStore.profile?.dns ?? {};
  }
  get servers(): DnsServer[] {
    return this.dns.servers ?? [];
  }
  get rules(): DnsRuleDto[] {
    return this.dns.rules ?? [];
  }
  get sets(): RuleSet[] {
    return profileStore.profile?.rule_sets ?? [];
  }
  hosts: HostName[] = $derived(hostNames(this.dns.hosts ?? []));

  items: Item[] = $derived.by(() => {
    if (this.tab === "rules") {
      return this.rules.map((rule) => ({ list: "rules", id: rule.id, name: dnsRuleLook(rule, this.sets).name, rule }));
    }
    if (this.tab === "hosts") {
      return this.hosts.map((host) => ({ list: "hosts", id: host.domain, name: host.domain, host }));
    }
    return [];
  });
  chosen: Item[] = $derived.by(() => {
    const ids = new Set(this.picked);
    return this.items.filter((item) => ids.has(item.id));
  });

  open(tab: DnsTab, panel: Panel | null = null) {
    this.tab = tab;
    this.panel = panel;
    this.stopPicking();
  }
  protected get openId(): RowId | null {
    return this.panel && "id" in this.panel ? this.panel.id : null;
  }
  protected openRow(id: RowId) {
    this.panel = { kind: "open", id };
  }

  // ---- Saving. Every change reads the settings when its turn comes. ----

  /** Everything is written in one go, so rules never point at a server that is gone. */
  async #write(change: (dns: DnsConfig) => DnsConfig) {
    await this.#writes.run(async () => {
      const profile = profileStore.profile;
      if (!profile) throw new Error("No profile is open.");
      try {
        const now = $state.snapshot(profile.dns ?? {}) as DnsConfig;
        // Left-out lists are kept as they were, so empty ones have to be sent.
        const next = { ...change(now) };
        next.rules ??= [];
        next.hosts ??= [];
        profile.dns = next;
        await coreProfileUpdate({ id: profile.id, dns: next });
      } finally {
        await profileStore.refresh();
      }
    });
  }

  /** True when it was saved. The screen follows at once and is put right after. */
  async #save(title: string, change: (dns: DnsConfig) => DnsConfig): Promise<boolean> {
    try {
      await this.#write(change);
      return true;
    } catch (error) {
      appToast.error(error, { title });
      return false;
    }
  }

  /** Runs one form at a time, so a second click can't add a thing twice. */
  async #form(tab: DnsTab, id: () => RowId, title: string, change: (dns: DnsConfig) => DnsConfig) {
    if (this.busy) return false;
    this.busy = true;
    try {
      const saved = await this.#save(title, change);
      if (saved) this.open(tab, { kind: "open", id: id() });
      return saved;
    } finally {
      this.busy = false;
    }
  }

  setFakeIp(on: boolean) {
    return this.#save("Couldn't change FakeIP", (dns) => ({ ...dns, fake_ip: on }));
  }
  setDefault(tag: string) {
    return this.#save("Couldn't change it", (dns) => ({ ...dns, final_server: tag }));
  }

  saveServer(draft: DnsServerDraft, old: string | null) {
    const tag = old ?? `dns-${crypto.randomUUID()}`;
    return this.#form("servers", () => tag, old ? "Couldn't save the server" : "Couldn't add the server", (dns) => ({
      ...dns,
      servers: upsertDnsServer(dns.servers ?? [], draft, tag, old !== null),
    }));
  }

  async deleteServer(tag: string) {
    const profileId = profileStore.profile?.id;
    let before: DnsConfig = {};
    let to = LOCAL_DNS_SERVER_TAG;
    const saved = await this.#save("Couldn't delete the server", (dns) => {
      before = dns;
      const removed = removeDnsServer(dns, tag);
      to = removed.to;
      return removed.dns;
    });
    if (!saved) return;
    if (this.tab === "servers") this.panel = null;
    const { rules, isDefault } = dnsUses(before, tag);
    const parts = [isDefault && "Everything else", rules > 0 && countOf(rules, "rule")].filter(Boolean);
    const several = parts.length > 1 || (!isDefault && rules > 1);
    offerUndo({
      what: describeDeleted([dnsName(tag, before.servers ?? [])], "DNS servers"),
      description: parts.length
        ? `${parts.join(" and ")} now ${several ? "use" : "uses"} ${dnsName(to, this.servers)}`
        : undefined,
      profileId,
      undo: () => this.#write((dns) => returnDnsServer(dns, before, tag, to)),
    });
  }

  saveRule(rule: Omit<DnsRuleDto, "id">, old: string | null) {
    const id = old ?? crypto.randomUUID();
    return this.#form("rules", () => id, old ? "Couldn't save the rule" : "Couldn't add the rule", (dns) => {
      const rules = dns.rules ?? [];
      if (old && !rules.some((item) => item.id === old)) throw new Error("This rule was deleted.");
      return {
        ...dns,
        rules: old
          ? rules.map((item) => (item.id === old ? { ...rule, id } : item))
          : [{ ...rule, id }, ...rules],
      };
    });
  }

  changeRules(ids: RowId[], patch: Partial<Pick<DnsRuleDto, "enabled" | "target" | "comment">>) {
    const wanted = new Set(ids);
    return this.#save("Couldn't change it", (dns) => ({
      ...dns,
      rules: (dns.rules ?? []).map((rule) => (wanted.has(rule.id) ? { ...rule, ...patch } : rule)),
    }));
  }

  saveHost(name: HostName, old: string | null) {
    return this.#form("hosts", () => name.domain, "Couldn't save the name", (dns) => {
      if (name.domain !== old && dns.hosts?.some((host) => host.domain === name.domain)) {
        throw new Error("This name is already in the list.");
      }
      return { ...dns, hosts: writeHostName(dns.hosts ?? [], old, name, () => crypto.randomUUID()) };
    });
  }

  /** Turn rows of the open tab on or off. */
  turn(ids: RowId[], enabled: boolean) {
    if (this.tab === "rules") return this.changeRules(ids, { enabled });
    const wanted = new Set(ids);
    return this.#save("Couldn't change it", (dns) => ({
      ...dns,
      hosts: (dns.hosts ?? []).map((host) => (wanted.has(host.domain) ? { ...host, enabled } : host)),
    }));
  }

  /** Save a new order. Rules that appeared since the drag began stay on top. */
  reorder(ids: RowId[]) {
    const place = new Map(ids.map((id, i) => [id, i]));
    return this.#save("Couldn't move it", (dns) => ({
      ...dns,
      rules: [...(dns.rules ?? [])].sort((a, b) => (place.get(a.id) ?? -1) - (place.get(b.id) ?? -1)),
    }));
  }
  toTop(ids: RowId[]) {
    const all = this.rules.map((rule) => rule.id);
    return this.reorder([...all.filter((id) => ids.includes(id)), ...all.filter((id) => !ids.includes(id))]);
  }

  async delete(ids: RowId[]) {
    const { tab } = this;
    const gone = this.items.filter((item) => ids.includes(item.id));
    if (gone.length === 0) return;
    const keys = new Set<RowId>(gone.map((item) => item.id));
    const profileId = profileStore.profile?.id;
    let before: DnsConfig = {};
    const saved = await this.#save("Couldn't delete it", (dns) => {
      before = dns;
      return tab === "rules"
        ? { ...dns, rules: (dns.rules ?? []).filter((rule) => !keys.has(rule.id)) }
        : { ...dns, hosts: (dns.hosts ?? []).filter((host) => !keys.has(host.domain)) };
    });
    if (!saved) return;
    if (this.tab === tab) this.open(tab);
    offerUndo({
      what: describeDeleted(gone.map((item) => item.name), tab === "rules" ? "DNS rules" : "names"),
      profileId,
      undo: () =>
        this.#write((dns) => {
          if (tab === "rules") {
            const has = (tag: string) =>
              tag === "block" || tag === LOCAL_DNS_SERVER_TAG || dns.servers?.some((server) => server.tag === tag);
            const rules = restoreRemoved(dns.rules ?? [], before.rules ?? [], keys, (rule): RowId => rule.id);
            // Its server may have been deleted in the meantime.
            const target = dns.final_server || LOCAL_DNS_SERVER_TAG;
            return { ...dns, rules: rules.map((rule) => (has(rule.target) ? rule : { ...rule, target })) };
          }
          const list = before.hosts ?? [];
          const entries = new Set(list.filter((host) => keys.has(host.domain)).map((host) => host.id));
          return { ...dns, hosts: restoreRemoved<DnsHostEntry, string>(dns.hosts ?? [], list, entries, (host) => host.id) };
        }),
    });
  }
}

export const dnsView = new DnsView();
