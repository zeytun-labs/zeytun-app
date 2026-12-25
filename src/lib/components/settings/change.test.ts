import { beforeEach, expect, test, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  store: { settings: { hideOnClose: true, logLevel: "info" }, save: vi.fn() },
  error: vi.fn(),
}));
vi.mock("$lib/stores/settings.svelte", () => ({ settingsStore: mocks.store }));
vi.mock("$lib/toast", () => ({ appToast: { error: mocks.error } }));

import { changeSetting } from "./change";

beforeEach(() => {
  mocks.store.settings = { hideOnClose: true, logLevel: "info" };
  vi.clearAllMocks();
});

test("a change is saved once it has been applied", async () => {
  const apply = vi.fn(async () => expect(mocks.store.save).not.toHaveBeenCalled());
  expect(await changeSetting("hideOnClose", false, apply)).toBe(true);
  expect(mocks.store.settings.hideOnClose).toBe(false);
  expect(mocks.store.save).toHaveBeenCalledTimes(1);
});

test("a change that fails goes back, is not saved, and says so", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  expect(await changeSetting("logLevel", "debug", () => Promise.reject(new Error("no")))).toBe(false);
  expect(mocks.store.settings.logLevel).toBe("info");
  expect(mocks.store.save).not.toHaveBeenCalled();
  expect(mocks.error).toHaveBeenCalledTimes(1);
});

test("picking the same value does nothing", async () => {
  const apply = vi.fn();
  await changeSetting("logLevel", "info", apply);
  expect(apply).not.toHaveBeenCalled();
});
