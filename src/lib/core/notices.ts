import type { CoreNotification } from "$lib/stores/notifications.svelte";

/** What the button of a notification does. */
export type NoticeAction =
  | "update-subscription"
  | "download-sets"
  | "turn-on"
  | "download-update"
  | "install-update"
  | "copy-crash"
  | "see-wrapped";

export type Notice = {
  tone: "problem" | "good" | "info";
  title: string;
  text: string;
  action?: { label: string; does: NoticeAction };
  /** The page it is about. */
  page?: string;
};

type Names = { subscription: (id: string) => string | undefined; set: (tag: string) => string | undefined };

/**
 * The core also reports things nobody has to read: that it started, that the
 * mode changed, that a rule set was fine.
 */
export function worthShowing(item: Pick<CoreNotification, "code" | "severity">): boolean {
  if (item.severity >= 1) return item.code !== "CONNECTION_ASK";
  return ["SUBSCRIPTION_UPDATED", "GEOIP_UPDATED"].includes(item.code);
}

export function noticeOf(item: CoreNotification, names: Names): Notice {
  const attrs = item.attrs ?? {};
  const reason = item.message || attrs.error || "";
  switch (item.code) {
    case "SUBSCRIPTION_UPDATE_FAILED":
      return {
        tone: "problem",
        title: `${names.subscription(attrs.source_id) ?? "A subscription"} could not be updated`,
        text: reason || "The subscription server did not answer.",
        action: { label: "Try again", does: "update-subscription" },
        page: "/policy?tab=subscriptions",
      };
    case "SUBSCRIPTION_UPDATED":
      return {
        tone: "good",
        title: `${names.subscription(attrs.source_id) ?? "A subscription"} was updated`,
        text: `${attrs.added} ${attrs.added === "1" ? "server" : "servers"} added, ${attrs.removed} removed.`,
        page: "/policy?tab=subscriptions",
      };
    case "RULESET_INITIAL_FETCH_FAILED":
    case "RULESET_UPDATE_FAILED":
      return {
        tone: "problem",
        title: `${names.set(attrs.tag) ?? "A rule set"} could not be downloaded`,
        text: reason || "Its server did not answer.",
        action: { label: "Try again", does: "download-sets" },
        page: "/rule?tab=rulesets",
      };
    case "SERVICE_FATAL":
      return {
        tone: "problem",
        title: "Zeytun stopped by itself",
        text: reason || "Your apps are using the internet directly now.",
        action: { label: "Turn on again", does: "turn-on" },
      };
    case "APP_UPDATE_AVAILABLE":
      return {
        tone: "info",
        title: item.title,
        text: "You can keep using Zeytun while it downloads.",
        action: { label: "Download", does: "download-update" },
        page: "/settings?tab=updates",
      };
    case "APP_UPDATE_READY":
      return {
        tone: "info",
        title: item.title,
        text: "Zeytun closes and opens again to install it.",
        action: { label: "Install now", does: "install-update" },
        page: "/settings?tab=updates",
      };
    case "APP_UPDATE_FAILED":
      return { tone: "problem", title: item.title, text: reason, page: "/settings?tab=updates" };
    case "CRASH_DUMP":
      return {
        tone: "problem",
        title: item.title,
        text: reason,
        action: attrs.path ? { label: "Copy report", does: "copy-crash" } : undefined,
      };
    case "WRAPPED_READY":
      return {
        tone: "info",
        title: item.title,
        text: reason,
        action: attrs.period ? { label: "See it", does: "see-wrapped" } : undefined,
      };
    default:
      return {
        tone: item.severity >= 1 ? "problem" : item.code.endsWith("_UPDATED") ? "good" : "info",
        title: item.title || "Something happened",
        text: reason,
      };
  }
}

/** "now", "5 min", "2 h", "1 day", "3 days". */
export function shortAgo(at: number, now: number): string {
  const minutes = Math.floor(Math.max(0, now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min`;
  if (minutes < 1440) return `${Math.floor(minutes / 60)} h`;
  const days = Math.floor(minutes / 1440);
  return days === 1 ? "1 day" : `${days} days`;
}
