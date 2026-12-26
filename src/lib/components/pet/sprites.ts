// Pixel-art pets. Each sprite is a grid of letters: "." is empty (eyes are
// holes cut out of the body, so the background shows through), every other
// letter is a colour from that pet's palette. Designed in Figma (I10).

export const PET_KINDS = ["fox", "cat", "hedgehog", "mole", "blob", "packet"] as const;
export type PetKind = (typeof PET_KINDS)[number];
export type PetChoice = PetKind | "off";

export const PET_NAMES: Record<PetKind, string> = {
  fox: "Fox",
  cat: "Cat",
  hedgehog: "Hedgehog",
  mole: "Mole",
  blob: "Blob",
  packet: "Packet",
};

/** One grid cell, in CSS pixels. */
export const CELL = 4;

type Palette = Record<string, string>;
type Grid = readonly string[];

const PALETTES: Record<PetKind, Palette> = {
  fox: { e: "#1E1917", a: "#F2913D", d: "#D66A2A", w: "#FFF6EC", k: "#3A2A24", p: "#F9A7A0" },
  hedgehog: { e: "#1E1917", a: "#8C6B52", b: "#F2DDBA", k: "#3A2A24", p: "#F5A6A0" },
  mole: { e: "#1E1917", a: "#8A7A72", b: "#F28AA0", p: "#F7B6C2" },
  blob: { e: "#1E1917", a: "#7CCF00", h: "#C2F06A", p: "#F7A8B8" },
  packet: { e: "#1E1917", a: "#7CCF00", c: "#4E8A00", p: "#F7A8B8" },
  cat: { e: "#1E1917", a: "#9C98A6", d: "#76728A", w: "#FBF8F4", k: "#E9879A", p: "#F7AFC0" },
};

const FOX_SIT: Grid = [
  ".aa......aa.",
  ".ada....ada.",
  ".aaaaaaaaaa.",
  "aaaaaaaaaaaa",
  "aaaaaaaaaaaa",
  "aa.aaaaaa.aa",
  "aa.aaaaaa.aa",
  "wppwwkkwwppw",
  ".wwwwwwwwww.",
  "..wwwwwwww..",
  "..aawwwwaa..",
  "..aawwwwaa.a",
  "..aaaaaaaaww",
  "...dd..dd...",
];

const CAT_SIT: Grid = [
  ".a........a.",
  ".aa......aa.",
  ".apaaaaaapa.",
  "aaaadaadaaaa",
  "aaaaaddaaaaa",
  "aa.aaaaaa.aa",
  "aa.aaaaaa.aa",
  "appwwkkwwppa",
  ".aawwwwwwaa.",
  "..aaaaaaaa..",
  "..aawwwwaa.a",
  "..aawwwwaa.a",
  "..aaaaaaaaaa",
  "...dd..dd...",
];

const GRIDS: Record<PetKind, Record<string, Grid>> = {
  fox: {
    sit: FOX_SIT,
    // Tail up, for the wag.
    wag: [
      ...FOX_SIT.slice(0, 9),
      "..wwwwwwww.w",
      "..aawwwwaa.w",
      "..aawwwwaa.a",
      "..aaaaaaaaa.",
      "...dd..dd...",
    ],
  },
  hedgehog: {
    sit: [
      ".a..a..a..a.",
      ".aaaaaaaaaa.",
      "aaaaaaaaaaaa",
      "aaabbbbbbaaa",
      "aabbbbbbbbaa",
      "ab.bbbbbb.ba",
      "ab.bbbbbb.ba",
      "appbbkkbbppa",
      "aabbbbbbbbaa",
      ".aaabbbbaaa.",
      "..aaaaaaaa..",
      "...bb..bb...",
    ],
    // Curled into a spiky ball.
    ball: [
      ".a..a..a..a.",
      ".aaaaaaaaaa.",
      "aaaaaaaaaaaa",
      "aaaaaaaaaaa.",
      ".aaaaaaaaaaa",
      "aaaaaaaaaaa.",
      ".aaaaaaaaaaa",
      "aaaaaaaaaaaa",
      ".aaaaaaaaaa.",
      ".a..a..a..a.",
    ],
  },
  mole: {
    sit: [
      "...aaaaaa...",
      ".aaaaaaaaaa.",
      "aaaaaaaaaaaa",
      "aa.aaaaaa.aa",
      "aa.aaaaaa.aa",
      "appaabbaappa",
      ".aaaaaaaaaa.",
      "baaaaaaaaaab",
      ".aaaaaaaaaa.",
      "..bb....bb..",
    ],
  },
  blob: {
    sit: [
      "....aaaa....",
      "..aaaaaaaa..",
      ".ahhaaaaaaa.",
      ".haaaaaaaaa.",
      "aaa.aaaa.aaa",
      "aaa.aaaa.aaa",
      "aappaaaappaa",
      "aaaaaeeaaaaa",
      "aaaaaaaaaaaa",
      ".aaaaaaaaaa.",
    ],
    // Flattened after a landing.
    splat: [
      "...aaaaaa...",
      ".aaaaaaaaaa.",
      "aaaeaaaaeaaa",
      "appaaeeaappa",
      "aaaaaaaaaaaa",
    ],
    // Stretched while flying fast or dangling.
    stretch: [
      "..aaaa..",
      ".aaaaaa.",
      "ahaaaaaa",
      "haaaaaaa",
      "aa.aa.aa",
      "aa.aa.aa",
      "aaaaaaaa",
      "aaaaaaaa",
      ".aaaaaa.",
      ".aaaaaa.",
      "..aaaa..",
    ],
  },
  packet: {
    sit: [
      ".cccccccccc.",
      "cccccccccccc",
      "aaaaaaaaaaaa",
      "aaaaaaaaaaaa",
      "aa.aaaaaa.aa",
      "aa.aaaaaa.aa",
      "appaaaaaappa",
      "aaaaaaaaaaaa",
      ".aaaaaaaaaa.",
      "..cc....cc..",
    ],
  },
  cat: {
    sit: CAT_SIT,
    // Tail flicked up, with its dark tip showing.
    wag: [...CAT_SIT.slice(0, 8), ".aawwwwwwaad", "..aaaaaaaa.a", ...CAT_SIT.slice(10)],
  },
};

/** Eyes: [x, y] of the upper cell of each two-cell eye, per frame. */
const EYES: Record<PetKind, { lid: string; frames: Partial<Record<string, [number, number][]>> }> = {
  fox: { lid: "a", frames: { sit: [[2, 5], [9, 5]], wag: [[2, 5], [9, 5]] } },
  hedgehog: { lid: "b", frames: { sit: [[2, 5], [9, 5]] } },
  mole: { lid: "a", frames: { sit: [[2, 3], [9, 3]] } },
  blob: { lid: "a", frames: { sit: [[3, 4], [8, 4]], stretch: [[2, 4], [5, 4]] } },
  packet: { lid: "a", frames: { sit: [[2, 4], [9, 4]] } },
  cat: { lid: "a", frames: { sit: [[2, 5], [9, 5]], wag: [[2, 5], [9, 5]] } },
};

const setCell = (row: string, x: number, ch: string) => row.slice(0, x) + ch + row.slice(x + 1);

/** Fills the eye holes in black; a blink turns the upper cell into a lid. */
function withEyes(grid: Grid, kind: PetKind, frame: string, blink: boolean): Grid {
  const { lid, frames } = EYES[kind];
  const eyes = frames[frame] ?? [];
  return grid.map((row, y) =>
    eyes.reduce((line, [x, top]) => {
      if (y === top) return setCell(line, x, blink ? lid : "e");
      if (y === top + 1) return setCell(line, x, "e");
      return line;
    }, row),
  );
}

const FLAME_PALETTE: Palette = { y: "#FFD34D", o: "#FF8A1F", r: "#E8461E" };
const FLAMES: Grid[] = [
  ["yyy", "oyo", ".o.", ".r."],
  ["yyy", "ooo", ".r.", "..."],
  ["yyy", "yoy", "oro", ".r."],
];

export interface Sprite {
  w: number;
  h: number;
  paths: { d: string; fill: string }[];
}

/** Turns a grid into one SVG path per colour, merging runs along each row. */
export function toSprite(grid: Grid, palette: Palette, cell = CELL): Sprite {
  const w = Math.max(...grid.map((row) => row.length));
  const byColour = new Map<string, string>();
  grid.forEach((row, y) => {
    let x = 0;
    while (x < row.length) {
      const ch = row[x];
      if (!(ch in palette)) {
        x++;
        continue;
      }
      let end = x;
      while (end < row.length && row[end] === ch) end++;
      const d = `M${x * cell} ${y * cell}H${end * cell}V${(y + 1) * cell}H${x * cell}Z`;
      byColour.set(ch, (byColour.get(ch) ?? "") + d);
      x = end;
    }
  });
  return {
    w: w * cell,
    h: grid.length * cell,
    paths: [...byColour].map(([ch, d]) => ({ d, fill: palette[ch] })),
  };
}

export type PetFrame = "sit" | "wag" | "ball" | "splat" | "stretch";

const cache = new Map<string, Sprite>();

export function petSprite(kind: PetKind, frame: PetFrame = "sit", blink = false): Sprite {
  const grids = GRIDS[kind];
  const name = frame in grids ? frame : "sit";
  const key = `${kind}:${name}:${blink}`;
  let sprite = cache.get(key);
  if (!sprite) {
    const grid = grids[name];
    sprite = toSprite(withEyes(grid, kind, name, blink), PALETTES[kind]);
    cache.set(key, sprite);
  }
  return sprite;
}

export const flameSprites: Sprite[] = FLAMES.map((grid) => toSprite(grid, FLAME_PALETTE, 3));

/** For tests: every grid is rectangular and uses only its palette. */
export function allGrids() {
  return PET_KINDS.flatMap((kind) =>
    Object.entries(GRIDS[kind]).map(([frame, grid]) => ({ kind, frame, grid, palette: PALETTES[kind] })),
  );
}

export function isPetChoice(value: unknown): value is PetChoice {
  return value === "off" || PET_KINDS.includes(value as PetKind);
}
