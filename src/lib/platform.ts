export type Platform = "macos" | "windows" | "linux";

export function detectPlatform(userAgent: string): Platform {
  if (/Macintosh|Mac OS X/i.test(userAgent)) return "macos";
  if (/Windows/i.test(userAgent)) return "windows";
  return "linux";
}

export const platform: Platform = detectPlatform(
  typeof navigator === "undefined" ? "" : navigator.userAgent,
);
