import { isWinter } from "./season";

/** Whether it is winter now. Zeytun can stay open for weeks, so it looks again every hour. */
class WinterNow {
  on = $state(isWinter(new Date()));
  #timer = 0;

  constructor() {
    if (typeof window === "undefined") return;
    this.#timer = window.setInterval(() => (this.on = isWinter(new Date())), 60 * 60 * 1000);
  }
}

export const winterNow = new WinterNow();
