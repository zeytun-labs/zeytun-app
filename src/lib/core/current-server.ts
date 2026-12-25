import { DEFAULT_POLICY_TAG } from "./constants";
import type { CoreProfile, Proxy } from "./types";

export type CurrentServer = {
  /** What to show as the server name. */
  name: string;
  /** The real server, once it is known. */
  proxy: Proxy | null;
  /** The group it was picked from, if any. */
  group: string | null;
};

/**
 * Follow the main choice down to the server traffic really leaves through.
 *
 * `live` maps a group tag to what the running core picked for it. Automatic
 * groups choose for themselves, so without it their server is unknown.
 * `start` asks the same about any other group.
 */
export function currentServer(
  profile: CoreProfile | null,
  live: Record<string, string> = {},
  start: string = DEFAULT_POLICY_TAG,
): CurrentServer | null {
  if (!profile) return null;
  let tag: string | null | undefined = start;
  let group: string | null = null;
  const seen = new Set<string>();

  while (tag && !seen.has(tag)) {
    seen.add(tag);
    const current: string = tag;
    const proxy = profile.proxies.find((item) => item.tag === current);
    if (proxy) return { name: proxy.title, proxy, group };

    const policy = profile.policies.find((item) => item.tag === current);
    if (!policy) {
      if (current === "direct") return { name: "Direct", proxy: null, group };
      return null;
    }
    if (current !== DEFAULT_POLICY_TAG) group = policy.name;
    const manual = (policy.kind ?? "selector") === "selector";
    tag = manual ? policy.selected_member_tag : live[current];
    // An automatic group that is not running yet: show the group itself.
    if (!tag && !manual) return { name: policy.name, proxy: null, group: null };
  }
  return null;
}
