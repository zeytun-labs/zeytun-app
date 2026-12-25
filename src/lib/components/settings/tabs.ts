import {
  DashboardSpeed01Icon,
  EthernetPortIcon,
  InformationCircleIcon,
  PencilEdit02Icon,
  RefreshIcon,
} from "@hugeicons/core-free-icons";

export const SETTINGS_TABS = [
  { id: "general", label: "General", icon: PencilEdit02Icon },
  { id: "network", label: "Network", icon: EthernetPortIcon },
  { id: "updates", label: "Updates", icon: RefreshIcon },
  { id: "addresses", label: "Test addresses", icon: DashboardSpeed01Icon },
  { id: "about", label: "About", icon: InformationCircleIcon },
] as const;

export type SettingsTab = (typeof SETTINGS_TABS)[number]["id"];

export function settingsTabOf(name: string | null): SettingsTab {
  return SETTINGS_TABS.find((tab) => tab.id === name)?.id ?? "general";
}
