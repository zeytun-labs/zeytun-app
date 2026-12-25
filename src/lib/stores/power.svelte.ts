import {
  appIsElevated,
  appRequestElevation,
  coreSetInboundMode,
  coreSetListenPort,
  coreSetSystemProxy,
  coreStart,
  coreStop,
  tunNeedsPermission,
} from "$lib/core/api";
import { errorMessage } from "$lib/errors";
import {
  classifyStartError,
  coverModeOf,
  resumeAfterRestart,
  type CoverMode,
  type PowerError,
} from "$lib/power";
import { playSound } from "$lib/sounds";
import { profileStore } from "./profile.svelte";
import { settingsStore } from "./settings.svelte";

export type PowerPhase = "off" | "starting" | "on" | "stopping";

const DEFAULT_PORT = 6060;

/** The one on/off state of the app, and everything Home's button does. */
class PowerStore {
  #pending = $state<"starting" | "stopping" | null>(null);
  /** Stop was pressed while turning on: finish starting, then stop. */
  #stopRequested = false;

  error = $state<PowerError | null>(null);
  /** When the core died without the user asking. */
  stoppedByItselfAt = $state<Date | null>(null);
  startedAt = $state<number | null>(null);
  savingMode = $state(false);
  /** TUN is about to make the system ask for a password: say so first. */
  askingPermission = $state(false);

  /// The backend's own state, read back after every change. The daemon's
  /// "running" event arrives later and would flash the wrong state.
  isOn = $derived(profileStore.runtime?.phase === "running");
  phase = $derived<PowerPhase>(this.#pending ?? (this.isOn ? "on" : "off"));
  mode = $derived<CoverMode>(coverModeOf(profileStore.profile?.local_proxy));
  port = $derived(
    profileStore.profile?.local_proxy.mixed_port ?? DEFAULT_PORT,
  );
  address = $derived(`127.0.0.1:${this.port}`);

  toggle() {
    if (this.phase === "off") return this.start();
    if (this.phase === "on") return this.stop();
    if (this.phase === "starting") this.#stopRequested = !this.#stopRequested;
    return Promise.resolve();
  }

  /**
   * `quiet` is the automatic start at launch: no sound. `allowed` is after the
   * user agreed that the system may ask for permission.
   */
  async start({ quiet = false, allowed = false }: { quiet?: boolean; allowed?: boolean } = {}) {
    if (this.#pending) return;
    this.#pending = "starting";
    this.#stopRequested = false;
    this.error = null;
    this.stoppedByItselfAt = null;
    this.askingPermission = false;
    this.#remember(true);
    let started = false;
    try {
      if (this.mode === "tun" && !allowed && (await tunNeedsPermission())) {
        this.askingPermission = true;
        return;
      }
      if (this.mode === "tun" && !quiet && !(await appIsElevated())) {
        // Windows: relaunches Zeytun as administrator; this window closes.
        resumeAfterRestart();
        await appRequestElevation();
        return;
      }
      await coreStart();
      started = true;
      this.startedAt ??= Date.now();
    } catch (error) {
      console.error("Failed to turn on:", error);
      resumeAfterRestart(false);
      this.error = classifyStartError(errorMessage(error), this.port);
      playSound("error");
    } finally {
      await this.#readBack();
      this.#pending = null;
    }
    if (!started) return;
    if (this.#stopRequested) return this.stop();
    if (!quiet) playSound("turn-on");
  }

  async stop() {
    if (this.#pending) return;
    this.#pending = "stopping";
    try {
      await coreStop();
      this.#remember(false);
      this.startedAt = null;
      playSound("turn-off");
    } finally {
      await this.#readBack();
      this.#pending = null;
    }
  }

  /** Only while off: the choice is saved and used at the next start. */
  async setMode(mode: CoverMode) {
    if (this.phase !== "off" || this.savingMode) return;
    this.savingMode = true;
    this.error = null;
    try {
      await coreSetInboundMode(mode === "tun" ? "tun" : "mixed");
      await coreSetSystemProxy(mode === "system-proxy");
    } finally {
      await this.#readBack();
      this.savingMode = false;
    }
  }

  async setPort(port: number) {
    await coreSetListenPort(port);
    if (this.error?.kind === "port") this.error = null;
    await this.#readBack();
  }

  /**
   * Called when the core's live status changes. Finds out whether it went away
   * on its own, and keeps the running time honest across restarts.
   */
  async onCoreStatus(status: string) {
    if (status === "running") this.startedAt = Date.now();
    if (this.#pending) return;
    const wasOn = this.isOn;
    await this.#readBack();
    const runtime = profileStore.runtime;
    if (wasOn && !this.isOn && !this.#pending && runtime?.message === "process exited") {
      this.stoppedByItselfAt = new Date();
      playSound("error");
    }
  }

  /** The user does not want the system's question now. */
  refusePermission() {
    this.askingPermission = false;
    this.#remember(false);
  }

  dismissProblem() {
    this.error = null;
    this.stoppedByItselfAt = null;
  }

  /** For "Restore last state" the next time Zeytun opens. */
  #remember(on: boolean) {
    if (settingsStore.settings.wasOn === on) return;
    settingsStore.settings.wasOn = on;
    settingsStore.save();
  }

  async #readBack() {
    try {
      await profileStore.refresh();
    } catch (error) {
      console.error("Profile refresh failed", error);
    }
  }
}

export const powerStore = new PowerStore();
