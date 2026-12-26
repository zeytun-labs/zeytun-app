import { describe, expect, it } from "vitest";
import { addSample, callsAnswer, filteringText, mappingText, megabits, outsideAddress, whenText } from "./tools";

const at = (elapsedMs: number, downloadCapacity: number, uploadCapacity = 0) => ({
  elapsedMs,
  downloadCapacity,
  uploadCapacity,
});

describe("speed test", () => {
  it("draws from zero and keeps time going forward", () => {
    let samples = addSample([], at(0, 0));
    expect(samples).toEqual([]);
    samples = addSample(samples, at(1000, 5e6));
    samples = addSample(samples, at(2000, 9e6, 1e6));
    // Download and upload report on their own, sometimes at the same moment.
    samples = addSample(samples, at(2000, 9e6, 2e6));
    expect(samples).toEqual([
      { at: 0, down: 0, up: 0 },
      { at: 1000, down: 5e6, up: 0 },
      { at: 2000, down: 9e6, up: 2e6 },
    ]);
  });

  it("keeps the line when the last answer has no time", () => {
    let samples = addSample([], at(1000, 5e6));
    samples = addSample(samples, at(2000, 9e6, 1e6));
    samples = addSample(samples, at(0, 8e6, 2e6));
    expect(samples).toEqual([
      { at: 0, down: 0, up: 0 },
      { at: 1000, down: 5e6, up: 0 },
      { at: 2000, down: 8e6, up: 2e6 },
    ]);
  });

  it("writes speeds the way people read them", () => {
    expect([92.4e6, 9.96e6, 8.42e6, 3e4, 0, 1.25e9].map(megabits)).toEqual(["92", "10.0", "8.4", "0.1", "0.0", "1,250"]);
  });
});

describe("calls test", () => {
  it("answers whether others can reach you", () => {
    expect(callsAnswer({ natMapping: 2, natTypeSupported: true }).kind).toBe("yes");
    expect(callsAnswer({ natMapping: 3, natTypeSupported: true }).kind).toBe("no");
    expect(callsAnswer({ natMapping: 4, natTypeSupported: true }).kind).toBe("no");
    expect(callsAnswer({ natMapping: 0, natTypeSupported: false }).kind).toBe("unknown");
    expect(callsAnswer({ natMapping: 0, natTypeSupported: true }).kind).toBe("unknown");
  });

  it("names what the core numbers mean", () => {
    expect(mappingText(4)).toBe("Different for each destination");
    expect(filteringText(1)).toBe("Anyone can reach you");
    expect(filteringText(0)).toBe("Unknown");
  });

  it("reads both kinds of address", () => {
    expect(outsideAddress("192.0.2.41:51820")).toBe("192.0.2.41, port 51820");
    expect(outsideAddress("[2001:db8::1]:40211")).toBe("2001:db8::1, port 40211");
    expect(outsideAddress("")).toBe("");
  });
});

it("says when a test ran", () => {
  const now = new Date(2026, 4, 10, 15).getTime();
  expect(whenText(new Date(2026, 4, 10, 14, 32).getTime(), now)).toBe("Today at 14:32");
  expect(whenText(new Date(2026, 4, 9, 9, 5).getTime(), now)).toBe("Yesterday at 09:05");
  expect(whenText(new Date(2026, 4, 3, 9, 5).getTime(), now)).toBe("3 May at 09:05");
});
