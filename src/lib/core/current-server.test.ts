import { describe, expect, it } from "vitest";
import { currentServer } from "./current-server";
import type { CoreProfile } from "./types";

const profile = (root: string, main: object) =>
  ({
    proxies: [
      { tag: "a", title: "Frankfurt 02" },
      { tag: "b", title: "Paris 01" },
    ],
    policies: [
      { tag: "root-policy", name: "General", kind: "selector", selected_member_tag: root },
      { tag: "main", name: "Main", members: ["a", "b"], ...main },
    ],
  }) as unknown as CoreProfile;

describe("currentServer", () => {
  it("follows a group to its server", () => {
    const got = currentServer(profile("main", { kind: "selector", selected_member_tag: "a" }));
    expect(got).toMatchObject({ name: "Frankfurt 02", group: "Main" });
  });
  it("handles a server picked without a group", () => {
    expect(currentServer(profile("b", {}))).toMatchObject({ name: "Paris 01", group: null });
  });
  it("asks the running core for automatic groups", () => {
    const auto = profile("main", { kind: "urltest" });
    expect(currentServer(auto)).toMatchObject({ name: "Main", proxy: null });
    expect(currentServer(auto, { main: "b" })).toMatchObject({ name: "Paris 01", group: "Main" });
  });
  it("survives direct, loops and missing entries", () => {
    expect(currentServer(profile("direct", {}))?.name).toBe("Direct");
    expect(currentServer(profile("main", { selected_member_tag: "main" }))).toBeNull();
    expect(currentServer(profile("gone", {}))).toBeNull();
    expect(currentServer(null)).toBeNull();
  });
});
