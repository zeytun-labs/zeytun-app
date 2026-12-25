import { expect, it } from "vitest";
import { clockText, levelText, logsText, shownLogs, type LogLine } from "./logs";

const at = new Date(2026, 4, 3, 14, 32, 8).getTime();
const lines: LogLine[] = [
  { id: 1, at, level: 4, message: "Connection to GitHub.com:443" },
  { id: 2, at: at + 1000, level: 3, message: "slow lookup for github.com" },
  { id: 3, at: at + 2000, level: 1, message: "cannot listen" },
  { id: 4, at: at + 3000, level: 5, message: "cache hit" },
];
const ids = (list: LogLine[]) => list.map((line) => line.id);

it("shows the newest first and filters by kind and words", () => {
  expect(ids(shownLogs(lines, "all", ""))).toEqual([4, 3, 2, 1]);
  expect(ids(shownLogs(lines, "warnings", ""))).toEqual([2]);
  expect(ids(shownLogs(lines, "errors", ""))).toEqual([3]);
  expect(ids(shownLogs(lines, "all", " github "))).toEqual([2, 1]);
  expect(ids(shownLogs(lines, "errors", "github"))).toEqual([]);
  expect(ids(lines)).toEqual([1, 2, 3, 4]);
});

it("names levels and time in plain words", () => {
  expect([0, 1, 2, 3, 4, 5, 6].map(levelText)).toEqual([
    "Error", "Error", "Error", "Warning", "Info", "Detail", "Detail",
  ]);
  expect(clockText(at)).toBe("14:32:08");
});

it("copies in the order things happened", () => {
  expect(logsText(shownLogs(lines, "all", "github"))).toBe(
    "2026-05-03 14:32:08 Info    Connection to GitHub.com:443\n2026-05-03 14:32:09 Warning slow lookup for github.com",
  );
});
