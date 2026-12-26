import { encode } from "uqr";

/** Zeytun's four leaves, drawn in a 40 by 40 box. */
export const LOGO_PATH =
  "M0 21.4821C10.2275 21.4821 18.5187 29.7726 18.5189 40C8.29146 40 0.000269965 31.7095 0 21.4821ZM40 21.4821C39.9997 31.7093 31.7093 39.9998 21.4821 40C21.4823 29.7727 29.7727 21.4823 40 21.4821ZM18.5189 0C18.5189 10.2276 10.2276 18.5189 0 18.5189C0 8.2913 8.2913 0 18.5189 0ZM21.4821 0C31.7095 0.000236235 40 8.29144 40 18.5189C29.7726 18.5187 21.4821 10.2275 21.4821 0Z";

const EYE = 7;
/** Empty space around the code; scanners need it. */
export const QUIET = 3;
/** Up to this many characters the code stays roomy with the stronger repair level. */
const SHORT = 150;

export type QrArt = {
  /** Modules along one side, without the space around. */
  size: number;
  /** Dots by distance from the middle, for growing outwards. Drawn with a round 0.5 stroke. */
  rings: string[];
  /** Top left corners of the three eyes. */
  eyes: { x: number; y: number }[];
  /** Where the logo goes. */
  logo: { at: number; size: number };
};

/** Throws when the text is too long for a code. */
export function qrArt(text: string): QrArt {
  // The logo hides about 5% of the code, and M repairs 15%.
  const { size, data } = encode(text, { ecc: text.length <= SHORT ? "Q" : "M", boostEcc: true, border: 0 });
  const far = size - EYE;
  const eyes = [
    { x: 0, y: 0 },
    { x: far, y: 0 },
    { x: 0, y: far },
  ];
  // Odd like the code itself, so it sits exactly in the middle.
  const hole = Math.floor((size * 0.22) / 2) * 2 + 1;
  const from = (size - hole) / 2;
  const middle = (size - 1) / 2;

  const rings: string[] = [];
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (!data[y][x]) continue;
      if (eyes.some((eye) => x >= eye.x && x < eye.x + EYE && y >= eye.y && y < eye.y + EYE)) continue;
      if (x >= from && x < from + hole && y >= from && y < from + hole) continue;
      const ring = Math.floor(Math.hypot(x - middle, y - middle) / 2);
      rings[ring] = `${rings[ring] ?? ""}M${x + 0.28} ${y + 0.28}h.44v.44h-.44z`;
    }
  }
  return {
    size,
    rings: Array.from(rings, (ring) => ring ?? ""),
    eyes,
    logo: { at: from + 0.75, size: hole - 1.5 },
  };
}

/** Two opposite corners are fuller, like the leaves of the logo. */
const leaf = (x: number, y: number, size: number, full: number, slight: number) => {
  const right = x + size;
  const bottom = y + size;
  return (
    `M${x + full} ${y}H${right - slight}Q${right} ${y} ${right} ${y + slight}V${bottom - full}` +
    `Q${right} ${bottom} ${right - full} ${bottom}H${x + slight}Q${x} ${bottom} ${x} ${bottom - slight}V${y + full}Q${x} ${y} ${x + full} ${y}Z`
  );
};
/** One eye: a ring, and its middle. Fill with `evenodd`. */
export const eyePath = (x: number, y: number) =>
  leaf(x, y, 7, 2.6, 1) + leaf(x + 1, y + 1, 5, 1.8, 0.6) + leaf(x + 2, y + 2, 3, 1.3, 0.4);

/** The whole code as a picture file, always dark on light. */
export function qrSvg(art: QrArt, pixels: number): string {
  const box = art.size + QUIET * 2;
  const dark = "#14260a";
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${pixels}" height="${pixels}" viewBox="${-QUIET} ${-QUIET} ${box} ${box}">` +
    `<rect x="${-QUIET}" y="${-QUIET}" width="${box}" height="${box}" fill="#fcfdf8"/>` +
    `<path d="${art.rings.join("")}" fill="${dark}" stroke="${dark}" stroke-width=".48" stroke-linejoin="round"/>` +
    `<path d="${art.eyes.map((eye) => eyePath(eye.x, eye.y)).join("")}" fill="${dark}" fill-rule="evenodd"/>` +
    `<path d="${LOGO_PATH}" fill="#4c8a00" transform="translate(${art.logo.at} ${art.logo.at}) scale(${art.logo.size / 40})"/>` +
    `</svg>`
  );
}
