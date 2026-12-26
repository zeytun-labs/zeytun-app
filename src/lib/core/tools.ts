import type { NetworkQualityTestProgressEvent, StunTestProgressEvent } from "$lib/core/api";

/** One moment of a speed test. Speeds are bits per second. */
export type SpeedSample = { at: number; down: number; up: number };

/** Adds what was just measured, keeping time going forward. */
export function addSample(
  samples: SpeedSample[],
  progress: Pick<NetworkQualityTestProgressEvent, "elapsedMs" | "downloadCapacity" | "uploadCapacity">,
): SpeedSample[] {
  const { elapsedMs, downloadCapacity: down, uploadCapacity: up } = progress;
  if (!down && !up) return samples;
  const at = Math.max(elapsedMs, samples.at(-1)?.at ?? 0);
  const earlier = samples.filter((sample) => sample.at < at);
  return [...(earlier.length ? earlier : [{ at: 0, down: 0, up: 0 }]), { at: Math.max(at, 1), down, up }];
}

/** "92", "8.4", "0.3": megabits a second. */
export function megabits(bits: number): string {
  const value = bits / 1_000_000;
  if (value >= 10) return Math.round(value).toLocaleString("en-US");
  return value > 0 && value < 0.1 ? "0.1" : value.toFixed(1);
}

export function measuring(progress: NetworkQualityTestProgressEvent | null): string {
  if (!progress?.idleLatencyMs) return "Measuring latency";
  return "Measuring download and upload";
}

/** "192.0.2.41:51820" or "[2001:db8::1]:51820" as words. */
export function outsideAddress(address: string): string {
  const found = address.match(/^\[?(.+?)\]?:(\d+)$/);
  return found ? `${found[1]}, port ${found[2]}` : address;
}

// Numbers from common/stun in zeytun-core.
const MAPPING: Record<number, string> = {
  2: "Same for every destination",
  3: "Different for each address",
  4: "Different for each destination",
};
const FILTERING: Record<number, string> = {
  1: "Anyone can reach you",
  2: "Only addresses you contacted",
  3: "Only exact places you contacted",
};
export const mappingText = (value: number) => MAPPING[value] ?? "Unknown";
export const filteringText = (value: number) => FILTERING[value] ?? "Unknown";

export type CallsAnswer = { kind: "yes" | "no" | "unknown"; title: string; text: string };

/** What the test means for calls and games. */
export function callsAnswer(result: Pick<StunTestProgressEvent, "natMapping" | "natTypeSupported">): CallsAnswer {
  if (!result.natTypeSupported || !MAPPING[result.natMapping]) {
    return {
      kind: "unknown",
      title: "Your outside address was found",
      text: "This test server cannot tell if others can reach you directly.",
    };
  }
  return result.natMapping === 2
    ? {
        kind: "yes",
        title: "Direct connections should work",
        text: "Your network keeps the same outside address for everyone.",
      }
    : {
        kind: "no",
        title: "Direct connections may not work",
        text: "Your network uses a different outside address for each person. Calls still work through a relay, but may be slower.",
      };
}

/** "Today at 14:32", "Yesterday at 09:05" or "3 May at 09:05". */
export function whenText(at: number, now = Date.now()): string {
  const day = new Date(at);
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  const time = day.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  if (at >= midnight) return `Today at ${time}`;
  if (at >= new Date(midnight).setDate(new Date(midnight).getDate() - 1)) return `Yesterday at ${time}`;
  return `${day.toLocaleDateString("en-GB", { day: "numeric", month: "long" })} at ${time}`;
}
