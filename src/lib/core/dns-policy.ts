import type { DnsServer, OutboundMode } from "./types";

export const FOLLOW_MODE_DETOUR = "follow-mode";
export const DNS_DIRECT_TAG_PREFIX = "__dns-direct-";

type NamedDnsServer = Pick<DnsServer, "tag" | "name">;

/** Explicit lookups must select the same half that connection-mode routing uses. */
export function dnsLookupServerTag(
  selectedTag: string | null,
  servers: readonly Pick<DnsServer, "tag" | "detour">[],
  outbound: OutboundMode,
): string | null {
  if (outbound === "direct" && selectedTag &&
    servers.some((server) => server.tag === selectedTag && server.detour === FOLLOW_MODE_DETOUR)) {
    return `${DNS_DIRECT_TAG_PREFIX}${selectedTag}`;
  }
  return selectedTag;
}

/** Who answered, from the name the core uses for it. */
export function dnsResolverLabel(
  tag: string | null | undefined,
  servers: readonly NamedDnsServer[] = [],
): string {
  const id = tag?.trim();
  if (!id || id.toLowerCase() === "internal") return "Zeytun";
  if (id === "local-dns") return "This computer";
  if (id === "fakeip") return "FakeIP";
  if (id === "local-hosts") return "Local hosts";
  const configured = servers.find((server) => server.tag === id)?.name.trim();
  if (configured) return configured;
  if (id.startsWith(DNS_DIRECT_TAG_PREFIX)) {
    const original = servers.find((server) => server.tag === id.slice(DNS_DIRECT_TAG_PREFIX.length))?.name.trim();
    return original ? `${original}, direct` : "A DNS server, direct";
  }
  return "Another DNS server";
}
