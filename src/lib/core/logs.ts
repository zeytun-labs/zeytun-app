export type LogLine = { id: number; at: number; level: number; message: string };
export type LogKind = "all" | "warnings" | "errors";

// Levels from zeytun-core: 0 panic, 1 fatal, 2 error, 3 warning, 4 info, 5 debug, 6 trace.
export const isError = (level: number) => level <= 2;
export const isWarning = (level: number) => level === 3;

export function levelText(level: number): string {
  if (isError(level)) return "Error";
  if (isWarning(level)) return "Warning";
  return level === 4 ? "Info" : "Detail";
}

export function clockText(at: number): string {
  return new Date(at).toLocaleTimeString("en-GB");
}

/** Newest first, the way the page shows them. */
export function shownLogs(lines: LogLine[], kind: LogKind, query: string): LogLine[] {
  const words = query.trim().toLowerCase();
  const wanted = (line: LogLine) =>
    (kind === "all" || (kind === "errors" ? isError(line.level) : isWarning(line.level))) &&
    (!words || line.message.toLowerCase().includes(words));
  return lines.filter(wanted).reverse();
}

/** For the clipboard: oldest first, with the date, one line each. */
export function logsText(shown: LogLine[]): string {
  return shown
    .map(
      (line) =>
        `${new Date(line.at).toLocaleDateString("en-CA")} ${clockText(line.at)} ${levelText(line.level).padEnd(7)} ${line.message}`,
    )
    .reverse()
    .join("\n");
}
