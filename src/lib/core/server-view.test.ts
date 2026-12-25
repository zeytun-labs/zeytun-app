import { expect, test } from "vitest";
import { agoText, dataUsed, endDate, everyText, readPasted, splitFlag } from "./server-view";

test("takes the flag out of the name", () => {
  expect(splitFlag("🇩🇪 Frankfurt 02")).toEqual({ flag: "🇩🇪", name: "Frankfurt 02" });
  expect(splitFlag("Paris | 🇫🇷 | fast")).toEqual({ flag: "🇫🇷", name: "Paris | | fast" });
  expect(splitFlag("🇳🇱")).toEqual({ flag: "🇳🇱", name: "🇳🇱" });
  expect(splitFlag("Office")).toEqual({ flag: null, name: "Office" });
});

test("reads server links", () => {
  const { items } = readPasted("vless://id@vienna.example.com:443?security=reality&type=tcp#Vienna%2001");
  expect(items[0]).toMatchObject({ kind: "server", protocol: "vless", host: "vienna.example.com", port: 443, name: "Vienna 01" });
  expect(readPasted("trojan://p@[2001:db8::1]:8443").items[0]).toMatchObject({ host: "2001:db8::1", port: 8443 });
});

test("reads a vmess link with a non-English name", () => {
  const json = JSON.stringify({ ps: "وین ۱", add: "a.example.com", port: "443" });
  const body = btoa(String.fromCharCode(...new TextEncoder().encode(json)));
  expect(readPasted(`vmess://${body}`).items[0]).toMatchObject({ name: "وین ۱", host: "a.example.com", port: 443 });
});

test("reads a fully encoded Shadowsocks link", () => {
  const body = btoa("aes-256-gcm:pass@ss.example.com:8388");
  expect(readPasted(`ss://${body}#Office`).items[0]).toMatchObject({ protocol: "shadowsocks", host: "ss.example.com", port: 8388, name: "Office" });
});

test("tells subscriptions from servers and counts what it can't read", () => {
  const { items, unknown } = readPasted("https://sub.example.com/abc#Personal\n\nhello\nvmess://???\nhy2://p@h.example.com:1");
  expect(items.map((i) => i.kind)).toEqual(["subscription", "server"]);
  expect(items[0]).toMatchObject({ name: "Personal", host: "sub.example.com" });
  expect(unknown).toBe(2);
});

test("says how long ago", () => {
  const now = 1_800_000_000_000;
  expect(agoText(now - 10_000, now)).toBe("just now");
  expect(agoText(now - 60_000, now)).toBe("1 minute ago");
  expect(agoText(now - 2 * 3_600_000, now)).toBe("2 hours ago");
  expect(agoText(now - 30 * 3_600_000, now)).toBe("yesterday");
  expect(agoText(null, now)).toBeNull();
});

test("says how often", () => {
  expect([1, 6, 24, 72, 168].map(everyText)).toEqual(["Every hour", "Every 6 hours", "Every day", "Every 3 days", "Every week"]);
});

test("describes data and end date", () => {
  const GB = 1024 ** 3;
  const info = { upload: 8 * GB, download: 40 * GB, total: 100 * GB, expire: 0 };
  expect(dataUsed(info)).toMatchObject({ used: "48 GB", total: "100 GB", short: "48 of 100 GB", percent: 48 });
  expect(dataUsed({ ...info, total: 0 })).toMatchObject({ short: "No data limit", percent: null });
  expect(dataUsed({ ...info, upload: 0, download: 5 * 1024 ** 2 })?.short).toBe("5 MB of 100 GB");
  expect(dataUsed(null)).toBeNull();
  expect(endDate(info)).toBeNull();
  const now = Date.UTC(2026, 11, 25, 12);
  const inDays = (d: number) => ({ ...info, expire: now / 1000 + d * 86_400 });
  expect(endDate(inDays(20), now)).toMatchObject({ left: "20 days left", date: "14 January 2027", ended: false });
  expect(endDate(inDays(0.5), now)?.left).toBe("Ends today");
  expect(endDate(inDays(-1), now)).toMatchObject({ left: "Ended", ended: true });
});
