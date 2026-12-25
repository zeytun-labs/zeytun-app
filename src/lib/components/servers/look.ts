import {
  Clock01Icon,
  DashboardSpeed02Icon,
  EthernetPortIcon,
  GlobeIcon,
  Link04Icon,
  Route01Icon,
  SplitIcon,
  Touch01Icon,
  PieChartIcon,
} from "@hugeicons/core-free-icons";
import type { GroupWay } from "$lib/core/groups";

export const WAY_ICONS: Record<GroupWay, typeof Touch01Icon> = {
  pick: Touch01Icon,
  fastest: DashboardSpeed02Icon,
  failover: Route01Icon,
  even: SplitIcon,
  share: PieChartIcon,
  website: GlobeIcon,
  while: Clock01Icon,
  least: EthernetPortIcon,
  row: Link04Icon,
};

/** Fields inside a panel sit darker than the card. */
export const FIELD = "bg-background border-border h-9.5 w-full rounded-full px-3.5 text-[13px]";
export const WELL = "bg-background border-border rounded-[20px] border p-1";
