import { toast } from "svelte-sonner";
import { settingsStore } from "$lib/stores/settings.svelte";

/**
 * Zeytun's own short sounds, made with Web Audio: no files to ship and nothing
 * licensed. They confirm things the user just did or needs to know about, so
 * nothing plays for background work.
 */
export type SoundName =
  | "turn-on"
  | "turn-off"
  | "error"
  | "success"
  | "switch-on"
  | "switch-off"
  | "ask"
  | "tap";

type Note = {
  /** Hz, and where it glides to by the end of the note. */
  from: number;
  to?: number;
  /** Seconds. */
  at: number;
  length: number;
  gain: number;
  type?: OscillatorType;
};

const SOUNDS: Record<SoundName, Note[]> = {
  // Rising fifth, then the octave: "it's running".
  "turn-on": [
    { from: 392, at: 0, length: 0.16, gain: 0.1 },
    { from: 587, at: 0.08, length: 0.18, gain: 0.1 },
    { from: 784, at: 0.17, length: 0.34, gain: 0.09 },
  ],
  // The same idea going down, and shorter.
  "turn-off": [
    { from: 587, at: 0, length: 0.14, gain: 0.08 },
    { from: 392, at: 0.09, length: 0.28, gain: 0.08 },
  ],
  error: [
    { from: 220, to: 208, at: 0, length: 0.14, gain: 0.1, type: "triangle" },
    { from: 185, to: 165, at: 0.15, length: 0.26, gain: 0.1, type: "triangle" },
  ],
  success: [
    { from: 659, at: 0, length: 0.1, gain: 0.05 },
    { from: 988, at: 0.07, length: 0.2, gain: 0.05 },
  ],
  // Two soft knocks: someone is at the door.
  ask: [
    { from: 740, at: 0, length: 0.12, gain: 0.07 },
    { from: 740, at: 0.14, length: 0.2, gain: 0.06 },
  ],
  // Barely there: it plays with every change of place.
  tap: [{ from: 1250, to: 820, at: 0, length: 0.035, gain: 0.022 }],
  "switch-on": [{ from: 520, to: 780, at: 0, length: 0.06, gain: 0.05 }],
  "switch-off": [{ from: 620, to: 420, at: 0, length: 0.06, gain: 0.04 }],
};

let context: AudioContext | null = null;

function audio(): AudioContext | null {
  if (typeof AudioContext === "undefined") return null;
  return (context ??= new AudioContext());
}

function shouldPlay(): boolean {
  return (
    settingsStore.settings.soundsEnabled &&
    typeof document !== "undefined" &&
    !document.hidden
  );
}

export function playSound(name: SoundName, options: { force?: boolean } = {}) {
  if (!options.force && !shouldPlay()) return;
  try {
    const ctx = audio();
    if (!ctx) return;
    // The web view keeps audio suspended until the user clicks something.
    if (ctx.state === "suspended") void ctx.resume().catch(() => {});
    const now = ctx.currentTime + 0.01;
    for (const note of SOUNDS[name]) schedule(ctx, note, now);
  } catch (error) {
    // A missing audio device must never break the action that made the sound.
    console.warn("sound failed", error);
  }
}

function schedule(ctx: AudioContext, note: Note, base: number) {
  const start = base + note.at;
  const end = start + note.length;
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.type = note.type ?? "sine";
  osc.frequency.setValueAtTime(note.from, start);
  if (note.to) osc.frequency.exponentialRampToValueAtTime(note.to, end);
  // Short attack and a full fade-out, or the note clicks.
  gain.gain.setValueAtTime(0.0001, start);
  gain.gain.exponentialRampToValueAtTime(note.gain, start + 0.012);
  gain.gain.exponentialRampToValueAtTime(0.0001, end);
  osc.connect(gain).connect(ctx.destination);
  osc.start(start);
  osc.stop(end + 0.02);
}

const SWITCH = '[data-slot="switch"]';
const PLACES = '[role="tab"], [role="radio"], [role="checkbox"], [data-item], [data-nav]';
/** Already there, so a click changes nothing. */
const CHOSEN = '[data-state="active"], [role="radio"][aria-checked="true"], [data-active]';

/** Give every switch, tab, row and choice its sound from one place. */
export function installControlSounds(): () => void {
  const onClick = (event: MouseEvent) => {
    const target = event.target as Element | null;
    const control = target?.closest?.(SWITCH);
    if (!control) {
      const place = target?.closest?.(PLACES);
      if (place && !place.matches(CHOSEN) && !place.closest(":disabled")) playSound("tap");
      return;
    }
    if (control.hasAttribute("data-disabled")) return;
    // aria-checked still holds the old value on some paths; read it once the
    // click has been handled.
    queueMicrotask(() =>
      requestAnimationFrame(() =>
        playSound(
          control.getAttribute("aria-checked") === "true" ? "switch-on" : "switch-off",
        ),
      ),
    );
  };
  // While capturing, what was chosen before the click still is.
  document.addEventListener("click", onClick, { capture: true });
  return () => document.removeEventListener("click", onClick, { capture: true });
}

/**
 * Errors and successes are already announced as toasts from every page, so
 * hook in there instead of asking each page to remember a sound.
 */
export function installToastSounds(): () => void {
  const { error, success } = toast;
  toast.error = (...args) => {
    playSound("error");
    return error(...args);
  };
  toast.success = (...args) => {
    playSound("success");
    return success(...args);
  };
  return () => {
    toast.error = error;
    toast.success = success;
  };
}
