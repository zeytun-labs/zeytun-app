import { z } from "zod";
import { DEFAULT_POLICY_TAG } from "./constants";
import { FOLLOW_MODE_DETOUR } from "./dns-policy";
import {
  dnsAddressWithoutProtocol,
  LOCAL_DNS_SERVER_TAG,
  type DnsProtocol,
} from "./dns-servers";
import { readHost } from "./rules";
import type {
  DnsConfig,
  DnsHostEntry,
  DnsRuleDto,
  DnsRuleKind,
  DnsServer,
  OutboundMode,
  RuleSet,
} from "./types";

export const LOCAL_NAME = "This computer";
/** The server for names no rule matched. */
export const defaultServer = (dns: DnsConfig | null | undefined): string =>
  dns?.final_server?.trim() || LOCAL_DNS_SERVER_TAG;

export function dnsName(tag: string, servers: readonly DnsServer[]): string {
  if (tag === "block") return "Block";
  if (tag === LOCAL_DNS_SERVER_TAG) return LOCAL_NAME;
  return servers.find((server) => server.tag === tag)?.name || "Missing DNS server";
}

/** Where questions to this DNS server go right now: a group, a server, or "direct". */
export function dnsWay(tag: string, servers: readonly DnsServer[], mode: OutboundMode): string {
  if (tag === "block") return "block";
  const detour = servers.find((server) => server.tag === tag)?.detour?.trim();
  if (detour === FOLLOW_MODE_DETOUR) return mode === "direct" ? "direct" : DEFAULT_POLICY_TAG;
  return !detour || detour.toLowerCase() === "direct" ? "direct" : detour;
}

/** Who gets asked, in order. FakeIP does nothing while everything goes direct. */
export function lookupSteps(dns: DnsConfig | null | undefined, mode: OutboundMode): string[] {
  return [
    "Local hosts",
    "DNS rules",
    "Local names",
    ...(dns?.fake_ip && mode !== "direct" ? ["FakeIP"] : []),
    dnsName(defaultServer(dns), dns?.servers ?? []),
  ];
}

// ---- Servers ----

export type DnsKind = { protocol: DnsProtocol; label: string; hint: string; placeholder: string };
/** The first three are enough for almost everyone. */
export const DNS_KINDS: readonly DnsKind[] = [
  { protocol: "DoH", label: "Encrypted, HTTPS", hint: "Best for most networks", placeholder: "https://1.1.1.1/dns-query" },
  { protocol: "DoT", label: "Encrypted, TLS", hint: "Works on port 853", placeholder: "tls://dns.quad9.net" },
  { protocol: "UDP", label: "Plain", hint: "Your network can read it", placeholder: "192.168.1.1" },
  { protocol: "QUIC", label: "Encrypted, QUIC", hint: "Fast, but some networks block it", placeholder: "quic://dns.adguard-dns.com" },
  { protocol: "TCP", label: "Plain, TCP", hint: "For networks that block normal DNS", placeholder: "tcp://1.1.1.1" },
];

const KNOWN: [RegExp, string][] = [
  [/^(1\.1\.1\.[123]|1\.0\.0\.[123]|2606:4700:4700:|.*cloudflare)/, "Cloudflare"],
  [/^(8\.8\.8\.8|8\.8\.4\.4|2001:4860:4860:|dns\.google)/, "Google"],
  [/^(9\.9\.9\.|149\.112\.112\.|2620:fe:|.*quad9\.net)/, "Quad9"],
  [/^(94\.140\.1[45]\.|.*adguard)/, "AdGuard"],
  [/^(208\.67\.22[02]\.|.*opendns)/, "OpenDNS"],
];

const hostOf = (address: string): string => {
  const rest = dnsAddressWithoutProtocol(address.trim()).toLowerCase().split(/[/?]/, 1)[0];
  const bracketed = rest.match(/^\[([^\]]+)\]/)?.[1];
  if (bracketed) return bracketed;
  return rest.split(":").length === 2 ? rest.split(":")[0] : rest;
};

/** A name for a server from its address, so nobody has to think of one. */
export function suggestDnsName(address: string): string {
  const host = hostOf(address);
  return KNOWN.find(([pattern]) => pattern.test(host))?.[1] ?? host;
}

/** An address inside the home or office network. */
export const isNearby = (address: string): boolean =>
  /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|127\.|169\.254\.|f[cd][0-9a-f]{2}:|fe80:|::1$)/.test(hostOf(address));

export function dnsUses(dns: DnsConfig | null | undefined, tag: string): { rules: number; isDefault: boolean } {
  return {
    rules: (dns?.rules ?? []).filter((rule) => rule.target === tag).length,
    isDefault: defaultServer(dns) === tag,
  };
}

/** Removes a server; what used it moves to the default, or to another server. */
export function removeDnsServer(dns: DnsConfig, tag: string): { dns: DnsConfig; to: string } {
  const servers = (dns.servers ?? []).filter((server) => server.tag !== tag);
  const wasDefault = defaultServer(dns) === tag;
  // Another server before this computer: the network may be able to read the latter.
  const to = wasDefault ? (servers[0]?.tag ?? LOCAL_DNS_SERVER_TAG) : defaultServer(dns);
  return {
    to,
    dns: {
      ...dns,
      servers,
      final_server: wasDefault ? to : dns.final_server,
      rules: (dns.rules ?? []).map((rule) => (rule.target === tag ? { ...rule, target: to } : rule)),
    },
  };
}

/** Undo of the above, on the settings as they are now. Later choices stay. */
export function returnDnsServer(now: DnsConfig, before: DnsConfig, tag: string, to: string): DnsConfig {
  const server = before.servers?.find((item) => item.tag === tag);
  const servers = [...(now.servers ?? [])];
  if (!server || servers.some((item) => item.tag === tag)) return now;
  servers.splice(Math.min(before.servers!.indexOf(server), servers.length), 0, server);
  const moved = new Set((before.rules ?? []).filter((rule) => rule.target === tag).map((rule) => rule.id));
  return {
    ...now,
    servers,
    final_server: defaultServer(before) === tag && defaultServer(now) === to ? tag : now.final_server,
    rules: (now.rules ?? []).map((rule) =>
      moved.has(rule.id) && rule.target === to ? { ...rule, target: tag } : rule,
    ),
  };
}

// ---- Rules ----

export function dnsRuleLook(
  rule: Pick<DnsRuleDto, "kind" | "value">,
  sets: readonly RuleSet[],
): { name: string; type: string } {
  if (rule.kind === "ruleset") {
    const set = sets.find((item) => item.tag === rule.value);
    return { name: set ? set.name || set.tag : "Missing rule set", type: "rule set" };
  }
  if (rule.kind === "domain") return { name: rule.value, type: "exact name" };
  // The core reads ".example.com" as only what is under example.com.
  return rule.value.startsWith(".")
    ? { name: rule.value.slice(1), type: "only subdomains" }
    : { name: rule.value, type: "and subdomains" };
}

type Read<T> = { value: T } | { problem: string };

const isIp = (text: string) => z.ipv4().safeParse(text).success || z.ipv6().safeParse(text).success;
/** A name DNS can be asked about. Links are fine, only their host is used. */
export function readDnsName(text: string): Read<string> {
  const typed = text.trim();
  if (!typed) return { problem: "Type a name" };
  const host = readHost(typed)?.replace(/\.$/, "") ?? null;
  if (host && isIp(host)) return { problem: "This is an address, not a name" };
  const valid =
    host &&
    host.length <= 253 &&
    host.split(".").every((label) => label.length <= 63 && /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$/.test(label));
  return valid ? { value: host } : { problem: "This does not look like a name" };
}

export function readDnsRule(kind: DnsRuleKind, text: string): Read<string> {
  if (kind === "ruleset") return text ? { value: text } : { problem: "Pick a rule set" };
  const under = kind === "domain_suffix" ? text.trim().match(/^\*?\.(.+)$/)?.[1] : undefined;
  const read = readDnsName(under ?? text);
  return "value" in read && under !== undefined ? { value: `.${read.value}` } : read;
}

// ---- Local hosts. The app stores one entry per address; people think per name. ----

export type HostName = { domain: string; addresses: string[]; enabled: boolean };

export function hostNames(hosts: readonly DnsHostEntry[]): HostName[] {
  const names = new Map<string, HostName>();
  for (const host of hosts) {
    const name = names.get(host.domain);
    if (!name) names.set(host.domain, { domain: host.domain, addresses: [host.address], enabled: host.enabled });
    else {
      if (!name.addresses.includes(host.address)) name.addresses.push(host.address);
      name.enabled ||= host.enabled;
    }
  }
  return [...names.values()];
}

/** Empty fields are skipped, so a spare one does no harm. */
export function readHostAddresses(texts: readonly string[]): Read<string[]> {
  const addresses = texts.map((text) => text.trim().toLowerCase()).filter(Boolean);
  if (addresses.length === 0) return { problem: "Type an address" };
  const wrong = addresses.find((address) => !isIp(address));
  return wrong ? { problem: `“${wrong}” is not an IP address` } : { value: [...new Set(addresses)] };
}

/** Writes one name, in the place of `old` when there was one. */
export function writeHostName(
  hosts: readonly DnsHostEntry[],
  old: string | null,
  name: HostName,
  newId: () => string,
): DnsHostEntry[] {
  const at = old === null ? 0 : hosts.findIndex((host) => host.domain === old);
  if (at < 0) throw new Error("This name was deleted.");
  const mine = hosts.filter((host) => host.domain === old);
  const entries = name.addresses.map((address, i) => ({
    id: mine[i]?.id ?? newId(),
    domain: name.domain,
    address,
    enabled: name.enabled,
  }));
  const before = hosts.slice(0, at).filter((host) => host.domain !== old);
  return [...before, ...entries, ...hosts.slice(at).filter((host) => host.domain !== old)];
}
