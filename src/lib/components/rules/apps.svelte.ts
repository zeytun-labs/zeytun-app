import { SvelteMap } from "svelte/reactivity";
import { convertFileSrc } from "@tauri-apps/api/core";
import { coreResolveProcess } from "$lib/core/api";
import type { RuleMatch } from "$lib/core/rules";

/** Icons of apps, by rule. Looked up once each while the app is open. */
const icons = new SvelteMap<string, string | null>();
const asked = new Set<string>();

const keyOf = (rule: RuleMatch) => `${rule.kind}|${rule.value}`;

export const appIcon = (rule: RuleMatch): string | null => icons.get(keyOf(rule)) ?? null;

export function askAppIcon(rule: RuleMatch) {
  const key = keyOf(rule);
  if (asked.has(key)) return;
  asked.add(key);
  coreResolveProcess(rule.kind, rule.value).then(
    (app) => icons.set(key, app?.iconPath ? convertFileSrc(app.iconPath) : null),
    () => icons.set(key, null),
  );
}
