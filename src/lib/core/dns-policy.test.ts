import { expect, test } from "vitest";
import type { DnsServer } from "./types";
import { dnsLookupServerTag, dnsResolverLabel } from "./dns-policy";

const servers: DnsServer[] = [
  { tag: "google", name: "Google", address: "https://8.8.8.8/dns-query", detour: "follow-mode" },
  { tag: "local-net", name: "Local network", address: "1.1.1.1", detour: "direct" },
  { tag: "legacy", name: "Legacy", address: "9.9.9.9" },
  { tag: "fixed-proxy", name: "Fixed proxy", address: "8.8.4.4", detour: "my-proxy" },
];

test("follow-mode explicit lookups choose the Direct half only in Direct mode", () => {
  expect(dnsLookupServerTag("google", servers, "direct")).toBe("__dns-direct-google");
  expect(dnsLookupServerTag("google", servers, "global")).toBe("google");
  expect(dnsLookupServerTag("google", servers, "rule")).toBe("google");
  expect(dnsLookupServerTag("fixed-proxy", servers, "direct")).toBe("fixed-proxy");
  expect(dnsLookupServerTag("local-net", servers, "direct")).toBe("local-net");
  expect(dnsLookupServerTag("legacy", servers, "direct")).toBe("legacy");
  expect(dnsLookupServerTag(null, servers, "direct")).toBeNull();
  expect(dnsLookupServerTag("local-dns", servers, "direct")).toBe("local-dns");
});

test("runtime resolver IDs get readable names, including generated Direct halves", () => {
  expect(dnsResolverLabel("google", servers)).toBe("Google");
  expect(dnsResolverLabel("__dns-direct-google", servers)).toBe("Google, direct");
  expect(dnsResolverLabel("__dns-direct-removed", servers)).toBe("A DNS server, direct");
  expect(dnsResolverLabel("local-dns")).toBe("This computer");
  expect(dnsResolverLabel("fakeip")).toBe("FakeIP");
  expect(dnsResolverLabel("local-hosts")).toBe("Local hosts");
  expect(dnsResolverLabel("removed-internal-id")).toBe("Another DNS server");
  expect(dnsResolverLabel("internal")).toBe("Zeytun");
  expect(dnsResolverLabel(null)).toBe("Zeytun");
});
