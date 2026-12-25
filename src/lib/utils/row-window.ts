export interface RowWindowInput {
  total: number;
  rowHeight: number;
  /** Scroll position relative to the first row; negative while above it. */
  scrollTop: number;
  viewportHeight: number;
  overscan: number;
}

/** The half-open range of fixed-height rows worth having in the DOM. */
export function rowWindow({
  total,
  rowHeight,
  scrollTop,
  viewportHeight,
  overscan,
}: RowWindowInput): { start: number; end: number } {
  const size = Math.ceil(viewportHeight / rowHeight) + 1 + overscan * 2;
  const first = Math.floor(Math.max(0, scrollTop) / rowHeight) - overscan;
  // Clamp to the end too, so a list that just got shorter still shows rows.
  const start = Math.max(0, Math.min(first, total - size));
  return { start, end: Math.min(total, start + size) };
}
