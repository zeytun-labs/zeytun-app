import type { SubscriptionSource } from "./types";

const FLAG = /[\u{1F1E6}-\u{1F1FF}]{2}/u;

/** Providers put the country's flag in the name; show it as an icon instead. */
export function splitFlag(title: string): { flag: string | null; name: string } {
  const flag = title.match(FLAG)?.[0] ?? null;
  if (!flag) return { flag: null, name: title };
  const name = title.replace(FLAG, "").replace(/\s{2,}/g, " ").trim();
  return { flag, name: name || title };
}

const PROTOCOLS: Record<string, string> = {
  vless: "VLESS",
  vmess: "VMess",
  trojan: "Trojan",
  shadowsocks: "Shadowsocks",
  hysteria2: "Hysteria2",
  tuic: "TUIC",
  socks: "SOCKS",
  http: "HTTP",
  chain: "Servers in a row",
};
export const protocolLabel = (protocol: string) =>
  PROTOCOLS[protocol.toLowerCase()] ?? protocol.toUpperCase();

export type Pasted =
  | { kind: "subscription"; url: string; name: string; host: string }
  | {
      kind: "server";
      link: string;
      protocol: string;
      name: string;
      host: string;
      port: number | null;
    };

const SCHEMES: Record<string, string> = {
  vless: "vless",
  vmess: "vmess",
  svmess: "vmess",
  trojan: "trojan",
  ss: "shadowsocks",
  shadowsocks: "shadowsocks",
  hysteria2: "hysteria2",
  hy2: "hysteria2",
  tuic: "tuic",
  socks: "socks",
  socks5: "socks",
};

function decodeBase64(text: string): string | null {
  try {
    const raw = atob(text.replace(/-/g, "+").replace(/_/g, "/").replace(/=+$/, ""));
    return new TextDecoder().decode(Uint8Array.from(raw, (c) => c.charCodeAt(0)));
  } catch {
    return null;
  }
}

function decodeText(text: string): string {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

/** "[::1]:443" or "host:443" */
function hostAndPort(text: string): { host: string; port: number | null } {
  const match = text.match(/^(\[[^\]]+\]|[^:/?#]+)(?::(\d+))?/);
  return {
    host: match?.[1].replace(/^\[|\]$/g, "") ?? "",
    port: match?.[2] ? Number(match[2]) : null,
  };
}

function readServer(line: string): Pasted | null {
  const [scheme, rest] = line.split("://", 2);
  const protocol = SCHEMES[scheme.toLowerCase()];
  if (!protocol || !rest) return null;
  const hash = line.indexOf("#");
  const title = hash >= 0 ? decodeText(line.slice(hash + 1)).trim() : "";
  let body = line.slice(scheme.length + 3).split(/[#?]/)[0];

  if (protocol === "vmess") {
    try {
      const data = JSON.parse(decodeBase64(body) ?? "") as Record<string, unknown>;
      const host = String(data.add ?? "");
      const port = Number(data.port);
      return {
        kind: "server",
        link: line,
        protocol,
        host,
        port: Number.isInteger(port) && port > 0 ? port : null,
        name: String(data.ps ?? "").trim() || title || host || "New server",
      };
    } catch {
      return null;
    }
  }
  // Older Shadowsocks links hide everything, address included.
  if (protocol === "shadowsocks" && !body.includes("@")) body = decodeBase64(body) ?? body;
  const { host, port } = hostAndPort(body.slice(body.lastIndexOf("@") + 1));
  if (!host) return null;
  return { kind: "server", link: line, protocol, host, port, name: title || host };
}

/**
 * Work out what was pasted, one entry per line. Lines that are neither a
 * server link nor a web address are counted, not dropped silently.
 */
export function readPasted(text: string): { items: Pasted[]; unknown: number } {
  const items: Pasted[] = [];
  let unknown = 0;
  for (const line of text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean)) {
    if (/^https?:\/\//i.test(line)) {
      try {
        const url = new URL(line);
        items.push({
          kind: "subscription",
          url: line,
          host: url.hostname,
          name: decodeText(url.hash.slice(1)).trim() || url.hostname,
        });
      } catch {
        unknown++;
      }
      continue;
    }
    const server = readServer(line);
    if (server) items.push(server);
    else unknown++;
  }
  return { items, unknown };
}

const plural = (n: number, one: string) => `${n} ${n === 1 ? one : `${one}s`}`;
export const countOf = plural;

/** "just now", "5 minutes ago", "yesterday", "3 days ago". */
export function agoText(at: number | null | undefined, now = Date.now()): string | null {
  if (!at || at <= 0) return null;
  const minutes = Math.floor(Math.max(0, now - at) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${plural(minutes, "minute")} ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${plural(hours, "hour")} ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? "yesterday" : `${days} days ago`;
}

/** "6 hours" → "Every 6 hours", 24 → "Every day". */
export function everyText(hours: number): string {
  if (hours === 1) return "Every hour";
  if (hours % 24 !== 0) return `Every ${hours} hours`;
  const days = hours / 24;
  return days === 1 ? "Every day" : days === 7 ? "Every week" : `Every ${days} days`;
}

const GB = 1024 ** 3;
const size = (bytes: number) => {
  const [value, unit] =
    bytes >= 1024 * GB
      ? [bytes / (1024 * GB), "TB"]
      : bytes >= GB || bytes === 0
        ? [bytes / GB, "GB"]
        : [bytes / 1024 ** 2, "MB"];
  return { value: String(value >= 100 ? Math.round(value) : Number(value.toFixed(1))), unit };
};

export type DataLeft = {
  /** "48 GB" */
  used: string;
  /** "100 GB", or null when there is no limit or it is unknown. */
  total: string | null;
  /** "48 of 100 GB", "No data limit" */
  short: string;
  percent: number | null;
};

export function dataUsed(info: SubscriptionSource["userinfo"]): DataLeft | null {
  if (!info) return null;
  const usedBytes = (info.upload ?? 0) + (info.download ?? 0);
  const used = size(usedBytes);
  if (!info.total) {
    return { used: `${used.value} ${used.unit}`, total: null, short: "No data limit", percent: null };
  }
  const total = size(info.total);
  return {
    used: `${used.value} ${used.unit}`,
    total: `${total.value} ${total.unit}`,
    short:
      used.unit === total.unit || usedBytes === 0
        ? `${used.value} of ${total.value} ${total.unit}`
        : `${used.value} ${used.unit} of ${total.value} ${total.unit}`,
    percent: Math.min(100, Math.round((usedBytes / info.total) * 100)),
  };
}

export type EndDate = {
  /** "20 days left", "Ends today", "Ended" */
  left: string;
  /** "14 January" */
  date: string;
  days: number;
  ended: boolean;
};

export function endDate(info: SubscriptionSource["userinfo"], now = Date.now()): EndDate | null {
  if (!info?.expire || info.expire <= 0) return null;
  const at = info.expire * 1000;
  const days = Math.floor((at - now) / 86_400_000);
  const sameYear = new Date(at).getFullYear() === new Date(now).getFullYear();
  const date = new Date(at).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
    ...(sameYear ? {} : { year: "numeric" }),
  });
  const ended = at <= now;
  const left = ended ? "Ended" : days < 1 ? "Ends today" : `${plural(days, "day")} left`;
  return { left, date, days, ended };
}
