import { describe, expect, it } from "vitest";
import type { CoreNotification } from "$lib/stores/notifications.svelte";
import { noticeOf, shortAgo, worthShowing } from "./notices";

const item = (code: string, severity = 0, more: Partial<CoreNotification> = {}): CoreNotification => ({
  id: "1",
  ts_ms: 0,
  scope: 0,
  code,
  severity,
  title: "",
  message: "",
  attrs: {},
  read: false,
  ...more,
});
const names = {
  subscription: (id: string) => ({ s1: "Work" })[id],
  set: (tag: string) => ({ ads: "Ads" })[tag],
};

describe("notices", () => {
  it("leaves out what nobody has to read", () => {
    expect(worthShowing(item("SERVICE_STARTED"))).toBe(false);
    expect(worthShowing(item("RULESET_READY"))).toBe(false);
    expect(worthShowing(item("CONNECTION_ASK", 1))).toBe(false);
    expect(worthShowing(item("SUBSCRIPTION_UPDATED"))).toBe(true);
    expect(worthShowing(item("RULESET_UPDATE_FAILED", 1))).toBe(true);
    expect(worthShowing(item("SERVICE_FATAL", 3))).toBe(true);
  });

  it("names what it is about and offers the way out", () => {
    const failed = noticeOf(item("SUBSCRIPTION_UPDATE_FAILED", 2, { attrs: { source_id: "s1" } }), names);
    expect(failed.title).toBe("Work could not be updated");
    expect(failed.text).toBe("The subscription server did not answer.");
    expect(failed.action?.does).toBe("update-subscription");
    expect(noticeOf(item("RULESET_UPDATE_FAILED", 2, { attrs: { tag: "ads" }, message: "404" }), names)).toMatchObject({
      title: "Ads could not be downloaded",
      text: "404",
    });
  });

  it("still reads well when the thing was deleted", () => {
    const attrs = { source_id: "gone", added: "1", removed: "0" };
    expect(noticeOf(item("SUBSCRIPTION_UPDATED", 0, { attrs }), names)).toMatchObject({
      tone: "good",
      title: "A subscription was updated",
      text: "1 server added, 0 removed.",
    });
  });

  it("shows older and unknown messages as they are", () => {
    const old = noticeOf(item("CRASH_DUMP", 2, { title: "Zeytun crashed" }), names);
    expect(old.title).toBe("Zeytun crashed");
    expect(old.action).toBeUndefined();
    expect(noticeOf(item("NEW_THING", 0), names).title).toBe("Something happened");
  });
});

it("says how long ago", () => {
  const min = 60_000;
  expect([0, 5, 130, 1500, 4400].map((m) => shortAgo(0, m * min))).toEqual(["now", "5 min", "2 h", "1 day", "3 days"]);
});
