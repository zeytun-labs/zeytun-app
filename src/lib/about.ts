// Words for versions, dates and release notes.

/** `0.2.7-beta` as people read it: `0.2.7 beta`. */
export function versionText(version: string): string {
  const [number, early] = version.replace(/^v/, "").split(/-(.*)/);
  return early ? `${number} ${early.replaceAll(".", " ")}` : number;
}

/** `2026-12` as `December 2026`. */
export function monthText(month: string): string {
  const [year, number] = month.split("-").map(Number);
  if (!year || !number) return month;
  return new Date(year, number - 1, 1).toLocaleDateString("en-US", { month: "long", year: "numeric" });
}

/** Sections of the notes that are not about what changed. */
const SKIPPED = /^(install|full changelog|contributors)/i;

/** What changed, one short line each, from the notes on GitHub. */
export function releaseHighlights(notes: string): string[] {
  const lines: string[] = [];
  let skipping = false;
  for (const line of notes.split(/\r?\n/)) {
    const heading = line.match(/^#+\s+(.*)/);
    if (heading) skipping = SKIPPED.test(heading[1]);
    const item = !skipping && line.match(/^[-*]\s+(.*)/);
    if (!item) continue;
    // A bold start is the short name of the change; the rest explains it.
    const text = item[1].match(/^\*\*(.+?)\*\*/)?.[1] ?? item[1];
    const plain = text
      .replace(/\s*\(\[#\d+\]\([^)]*\)\)/g, "")
      .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
      .replace(/[*`]/g, "")
      .trim()
      .replace(/\.$/, "");
    if (plain) lines.push(plain);
  }
  return lines;
}
