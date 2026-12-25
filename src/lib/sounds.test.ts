import { beforeEach, describe, expect, it, vi } from "vitest";

const settings = vi.hoisted(() => ({ soundsEnabled: true }));
vi.mock("$lib/stores/settings.svelte", () => ({ settingsStore: { settings } }));

const started = vi.fn();
class FakeContext {
  state = "running";
  currentTime = 0;
  destination = {};
  createOscillator() {
    const node = {
      type: "sine",
      frequency: { setValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() },
      connect: (next: unknown) => next,
      start: started,
      stop: vi.fn(),
    };
    return node;
  }
  createGain() {
    return {
      gain: { setValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() },
      connect: vi.fn(),
    };
  }
}

describe("playSound", () => {
  beforeEach(() => {
    started.mockClear();
    settings.soundsEnabled = true;
    vi.stubGlobal("AudioContext", FakeContext);
    vi.stubGlobal("document", { hidden: false });
  });

  it("plays when sounds are on", async () => {
    const { playSound } = await import("./sounds");
    playSound("turn-on");
    expect(started).toHaveBeenCalledTimes(3);
  });

  it("stays silent when turned off in Settings or when the window is hidden", async () => {
    const { playSound } = await import("./sounds");
    settings.soundsEnabled = false;
    playSound("error");
    settings.soundsEnabled = true;
    vi.stubGlobal("document", { hidden: true });
    playSound("error");
    expect(started).not.toHaveBeenCalled();
  });

  it("gives error and success messages a sound, and lets go again", async () => {
    const { installToastSounds } = await import("./sounds");
    const { toast } = await import("svelte-sonner");
    const before = toast.error;
    const remove = installToastSounds();
    toast.error("x");
    expect(started).toHaveBeenCalledTimes(2);
    remove();
    expect(toast.error).toBe(before);
  });
});
