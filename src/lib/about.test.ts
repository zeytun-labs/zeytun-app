import { expect, test } from "vitest";
import { monthText, releaseHighlights, versionText } from "./about";

test("versions read like words", () => {
  expect(versionText("0.2.7-beta")).toBe("0.2.7 beta");
  expect(versionText("0.1.0-alpha.3")).toBe("0.1.0 alpha 3");
  expect(versionText("v1.0.0")).toBe("1.0.0");
});

test("months read like words, and anything else is left alone", () => {
  expect(monthText("2026-12")).toBe("December 2026");
  expect(monthText("2026-01")).toBe("January 2026");
  expect(monthText("unknown")).toBe("unknown");
});

test("release notes become short lines without links, install steps or markup", () => {
  const notes = `## New
- **Undo for more deletes.** After you delete a policy, press **Undo**. ([#25](https://example.com/25))

## Fixed
- The menu bar icon no longer keeps the \`CPU\` busy. ([#25](https://example.com/25))

## Install
- Download the DMG below`;
  expect(releaseHighlights(notes)).toEqual([
    "Undo for more deletes",
    "The menu bar icon no longer keeps the CPU busy",
  ]);
  expect(releaseHighlights("")).toEqual([]);
});
