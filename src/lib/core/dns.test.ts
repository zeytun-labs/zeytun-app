import { describe, expect, it } from "vitest";
import {
  defaultServer,
  dnsName,
  dnsRuleLook,
  dnsUses,
  dnsWay,
  hostNames,
  isNearby,
  lookupSteps,
  readDnsName,
  readDnsRule,
  readHostAddresses,
  removeDnsServer,
  returnDnsServer,
  suggestDnsName,
  writeHostName,
} from "./dns";
import type { DnsConfig, DnsHostEntry, DnsServer, RuleSet } from "./types";

const servers: DnsServer[] = [
  { tag: "cf", name: "Cloudflare", address: "https://1.1.1.1/dns-query", detour: "follow-mode" },
  { tag: "home", name: "Home router", address: "192.168.1.1", detour: "direct" },
  { tag: "old", name: "Old", address: "9.9.9.9" },
  { tag: "video", name: "Video", address: "8.8.8.8", detour: "p-video" },
];
const dns: DnsConfig = {
  servers,
  final_server: "cf",
  rules: [
    { id: "a", kind: "domain", value: "nas.home", target: "home", enabled: true },
    { id: "b", kind: "domain_suffix", value: "x.com", target: "cf", enabled: false },
  ],
};

describe("DNS servers", () => {
  it("says where questions go now", () => {
    expect(dnsWay("cf", servers, "rule")).toBe("root-policy");
    expect(dnsWay("cf", servers, "global")).toBe("root-policy");
    expect(dnsWay("cf", servers, "direct")).toBe("direct");
    expect(dnsWay("home", servers, "global")).toBe("direct");
    // Saved before servers had a way: direct.
    expect(dnsWay("old", servers, "rule")).toBe("direct");
    expect(dnsWay("video", servers, "direct")).toBe("p-video");
    expect(dnsWay("local-dns", servers, "rule")).toBe("direct");
    expect(dnsWay("block", servers, "rule")).toBe("block");
  });

  it("names every target", () => {
    expect(["cf", "local-dns", "block", "gone"].map((tag) => dnsName(tag, servers))).toEqual([
      "Cloudflare",
      "This computer",
      "Block",
      "Missing DNS server",
    ]);
    expect(defaultServer({ final_server: " " })).toBe("local-dns");
  });

  it("leaves FakeIP out while it does nothing", () => {
    expect(lookupSteps({ ...dns, fake_ip: true }, "rule")).toEqual([
      "Local hosts",
      "DNS rules",
      "Local names",
      "FakeIP",
      "Cloudflare",
    ]);
    expect(lookupSteps({ ...dns, fake_ip: true }, "direct")).not.toContain("FakeIP");
  });

  it("suggests a name and spots nearby addresses", () => {
    expect(suggestDnsName("https://1.1.1.1/dns-query")).toBe("Cloudflare");
    expect(suggestDnsName("tls://dns.quad9.net:853")).toBe("Quad9");
    expect(suggestDnsName("[2001:4860:4860::8888]:53")).toBe("Google");
    expect(suggestDnsName("dns.example.org")).toBe("dns.example.org");
    expect(["192.168.1.1", "tcp://10.0.0.1:53", "fd00::1", "172.32.0.1", "1.1.1.1"].map(isNearby)).toEqual([
      true,
      true,
      true,
      false,
      false,
    ]);
  });
});

describe("deleting a DNS server", () => {
  it("moves its rules to the default", () => {
    expect(dnsUses(dns, "home")).toEqual({ rules: 1, isDefault: false });
    const { dns: next, to } = removeDnsServer(dns, "home");
    expect(to).toBe("cf");
    expect(next.rules?.map((rule) => rule.target)).toEqual(["cf", "cf"]);
    expect(next.servers?.map((server) => server.tag)).toEqual(["cf", "old", "video"]);
  });

  it("picks another default when the default goes", () => {
    const { dns: next, to } = removeDnsServer(dns, "cf");
    expect([to, next.final_server, next.rules?.[1].target]).toEqual(["home", "home", "home"]);
    expect(removeDnsServer({ servers: [servers[0]], final_server: "cf" }, "cf").to).toBe("local-dns");
  });

  it("comes back whole, without undoing what was changed since", () => {
    const { dns: next, to } = removeDnsServer(dns, "cf");
    expect(returnDnsServer(next, dns, "cf", to)).toEqual(dns);
    const changed = {
      ...next,
      final_server: "old",
      rules: next.rules!.map((rule) => (rule.id === "b" ? { ...rule, target: "block" } : rule)),
    };
    const back = returnDnsServer(changed, dns, "cf", to);
    expect(back.final_server).toBe("old");
    expect(back.rules?.map((rule) => rule.target)).toEqual(["home", "block"]);
    // A rule that used the other server all along stays there.
    expect(returnDnsServer(next, dns, "cf", to).rules?.[0].target).toBe("home");
  });
});

describe("DNS rules", () => {
  it("reads what was typed", () => {
    expect(readDnsRule("domain", " https://Mail.Example.com/inbox ")).toEqual({ value: "mail.example.com" });
    expect(readDnsRule("domain_suffix", "company.internal")).toEqual({ value: "company.internal" });
    expect(readDnsRule("domain_suffix", ".example.com")).toEqual({ value: ".example.com" });
    expect(readDnsRule("domain_suffix", "*.example.com")).toEqual({ value: ".example.com" });
    expect(readDnsRule("domain", "nas")).toEqual({ value: "nas" });
    for (const wrong of ["", "1.1.1.1", "a b", "my_host.lan", "-x.com"]) {
      expect(readDnsRule("domain", wrong), wrong).toHaveProperty("problem");
    }
    expect(readDnsRule("ruleset", "")).toHaveProperty("problem");
    expect(readDnsName("::1")).toHaveProperty("problem");
  });

  it("describes a rule", () => {
    const sets = [{ tag: "s1", name: "Iranian websites" }] as RuleSet[];
    expect(dnsRuleLook({ kind: "ruleset", value: "s1" }, sets).name).toBe("Iranian websites");
    expect(dnsRuleLook({ kind: "ruleset", value: "s2" }, sets).name).toBe("Missing rule set");
    expect(dnsRuleLook({ kind: "domain_suffix", value: ".x.com" }, sets)).toEqual({
      name: "x.com",
      type: "only subdomains",
    });
  });
});

describe("local hosts", () => {
  const entry = (id: string, domain: string, address: string, enabled = true): DnsHostEntry => ({
    id,
    domain,
    address,
    enabled,
  });
  const hosts = [
    entry("1", "router.home", "192.168.1.1"),
    entry("2", "nas.home", "192.168.1.40"),
    entry("3", "api.test", "127.0.0.1", false),
    entry("4", "nas.home", "fd00::40"),
  ];

  it("shows one row for each name", () => {
    expect(hostNames(hosts)).toEqual([
      { domain: "router.home", addresses: ["192.168.1.1"], enabled: true },
      { domain: "nas.home", addresses: ["192.168.1.40", "fd00::40"], enabled: true },
      { domain: "api.test", addresses: ["127.0.0.1"], enabled: false },
    ]);
  });

  it("keeps the place and ids of a changed name", () => {
    const next = writeHostName(
      hosts,
      "nas.home",
      { domain: "files.home", addresses: ["10.0.0.4", "10.0.0.5", "10.0.0.6"], enabled: true },
      () => "new",
    );
    expect(next.map((host) => `${host.id} ${host.domain}`)).toEqual([
      "1 router.home",
      "2 files.home",
      "4 files.home",
      "new files.home",
      "3 api.test",
    ]);
  });

  it("puts a new name first and refuses a deleted one", () => {
    const name = { domain: "tv.home", addresses: ["10.0.0.9"], enabled: true };
    expect(writeHostName(hosts, null, name, () => "new")[0].id).toBe("new");
    expect(writeHostName(hosts, null, name, () => "new")).toHaveLength(5);
    expect(() => writeHostName(hosts, "gone.home", name, () => "new")).toThrow();
  });

  it("checks addresses", () => {
    expect(readHostAddresses([" 10.0.0.1 ", "", "FD00::1", "10.0.0.1"])).toEqual({ value: ["10.0.0.1", "fd00::1"] });
    expect(readHostAddresses(["", " "])).toHaveProperty("problem");
    expect(readHostAddresses(["10.0.0.256"])).toHaveProperty("problem");
  });
});
