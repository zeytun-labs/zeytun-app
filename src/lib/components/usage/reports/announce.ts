import { goto } from "$app/navigation";
import { coreGetUsageTotals } from "$lib/core/api";
import { periodKey, periodName, periodSpan, readyOn, type Period } from "$lib/core/reports";
import { monthOf } from "$lib/core/usage-month";
import { notificationStore, SCOPE_APP } from "$lib/stores/notifications.svelte";
import { settingsStore } from "$lib/stores/settings.svelte";
import { appToast } from "$lib/toast";
import { usageView } from "../view.svelte";

const TOLD_KEY = "zeytun-wrapped-told";

/** The newest year or month that is ready. A year is only news until February. */
export function newest(now: Date, monthly: boolean, yearly: boolean): Period | null {
  const year = now.getMonth() === 0 ? now.getFullYear() - 1 : now.getFullYear();
  const wrapped: Period = { kind: "year", year };
  if (yearly && now >= readyOn(wrapped)) return wrapped;
  if (!monthly) return null;
  return { kind: "month", month: monthOf(new Date(now.getFullYear(), now.getMonth() - 1, 1)) };
}

/** Says once that a Wrapped is ready. */
export async function announceWrapped() {
  await settingsStore.init();
  const now = new Date();
  const { wrappedMonthly, wrappedYearly } = settingsStore.settings;
  const period = newest(now, wrappedMonthly, wrappedYearly);
  if (!period || localStorage.getItem(TOLD_KEY) === periodKey(period)) return;
  try {
    const [bytes] = await coreGetUsageTotals([periodSpan(period)]);
    // Remembered even when there was nothing: a finished month stays as it is.
    localStorage.setItem(TOLD_KEY, periodKey(period));
    if (!bytes) return;
  } catch (error) {
    console.error("Failed to look for a Wrapped:", error);
    return;
  }
  const title = `Your ${periodName(period, now)} is ready`;
  notificationStore.pushNotification({
    title,
    message: "See it in Usage, under Reports.",
    severity: 1,
    scope: SCOPE_APP,
    code: "WRAPPED_READY",
    attrs: { period: JSON.stringify(period) },
  });
  appToast.info(title, {
    duration: 12_000,
    action: {
      label: "See it",
      onClick: () => {
        usageView.openReport({ kind: "wrapped", period });
        void goto("/usage");
      },
    },
  });
}
