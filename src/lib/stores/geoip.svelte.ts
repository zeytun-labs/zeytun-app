import { toast } from "svelte-sonner";
import { appDetails, coreAutoUpdateGeoipDb, type GeoipAutoUpdate } from "$lib/core/api";
import { errorMessage } from "$lib/errors";
import { monthText } from "$lib/about";
import { notificationStore, SCOPE_SYSTEM } from "$lib/stores/notifications.svelte";

/**
 * The country database: which one is in use, and getting a newer one.
 *
 * Lives outside the component tree so a download keeps its spinner when the
 * page changes, and a second click cannot start another one over it.
 */
class GeoipStore {
  updating = $state(false);
  /** `YYYY-MM` of the database in use. */
  month = $state<string | null>(null);

  async loadMonth() {
    try {
      this.month = (await appDetails()).country_month;
    } catch (err) {
      console.error("Failed to read the country database month", err);
    }
  }

  /** Asked for by the user, so every outcome gets an answer. */
  async check() {
    const result = await this.#run().catch((err) => {
      toast.error("Couldn't update the country database", { description: errorMessage(err) });
      console.error("geoip update failed", err);
      return null;
    });
    if (!result) return;
    if (result.kind === "updated") this.#sayUpdated(result);
    else if (result.kind === "current") toast.success("You have the latest country database");
    else {
      toast.error("Couldn't update the country database", {
        description:
          result.kind === "update_failed" ? result.reason : "Zeytun couldn't reach the download server.",
      });
    }
  }

  /**
   * On launch. Silent by design: a server that does not answer, or nothing
   * newer, must never show up as a failure.
   */
  async autoUpdate() {
    const result = await this.#run().catch((err) => {
      console.error("geoip auto-update failed", err);
      return null;
    });
    if (result?.kind !== "updated") return;
    notificationStore.pushNotification({
      title: `Country database updated to ${monthText(result.month)}`,
      message: result.degraded_to_direct ? "Downloaded directly" : undefined,
      severity: 0,
      scope: SCOPE_SYSTEM,
      code: "GEOIP_UPDATED",
    });
    this.#sayUpdated(result);
  }

  async #run(): Promise<GeoipAutoUpdate | null> {
    if (this.updating) return null;
    this.updating = true;
    try {
      const result = await coreAutoUpdateGeoipDb();
      if (result.kind === "updated" || result.kind === "current") {
        this.month = result.month ?? this.month;
      }
      return result;
    } finally {
      this.updating = false;
    }
  }

  #sayUpdated(result: Extract<GeoipAutoUpdate, { kind: "updated" }>) {
    toast.success(`Country database updated to ${monthText(result.month)}`, {
      description: result.degraded_to_direct
        ? "Zeytun's own route didn't work, so it was downloaded directly."
        : undefined,
    });
  }
}

export const geoipStore = new GeoipStore();
