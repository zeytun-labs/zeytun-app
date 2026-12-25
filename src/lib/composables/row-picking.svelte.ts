export type RowId = number | string;

/** Rows picked to change together, with Shift, Ctrl or Cmd like in a file list. */
export abstract class RowPicking {
  picked = $state<RowId[]>([]);
  picking = $state(false);
  #anchor: RowId | null = null;

  protected abstract get openId(): RowId | null;
  protected abstract openRow(id: RowId): void;

  stopPicking() {
    this.picked = [];
    this.picking = false;
  }

  startPicking(id: RowId) {
    this.picking = true;
    this.picked = [id];
    this.#anchor = id;
  }

  /** A click on a row: opens it, or picks it with Shift, Ctrl or Cmd. */
  click(id: RowId, event: MouseEvent | null, visible: RowId[]) {
    const adding = !!event && (event.metaKey || event.ctrlKey);
    if (event?.shiftKey) {
      const from = visible.indexOf(this.#anchor ?? this.openId ?? id);
      const to = visible.indexOf(id);
      const range = visible.slice(Math.min(from, to), Math.max(from, to) + 1);
      this.picked = [...new Set([...(this.picking || adding ? this.picked : []), ...range])];
      this.picking = true;
      return;
    }
    if (this.picking || adding) {
      if (!this.picking) {
        const open = this.openId;
        this.picked = open !== null && open !== id && visible.includes(open) ? [open] : [];
        this.picking = true;
      }
      this.#anchor = id;
      this.picked = this.picked.includes(id)
        ? this.picked.filter((item) => item !== id)
        : [...this.picked, id];
      if (this.picked.length === 0) this.stopPicking();
      return;
    }
    this.#anchor = id;
    this.openRow(id);
  }
}
