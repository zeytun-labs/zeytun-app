import { convertFileSrc } from "@tauri-apps/api/core";
import { curveMonotoneX, line } from "d3-shape";
import { getProcessIcon } from "$lib/core/api";
import type { Card, CardRow, CardVisual } from "$lib/core/reports";
import { shareRoom } from "$lib/core/usage-month";

// Cards are drawn on a canvas, on screen and for sharing, so the image someone
// sends is the card they saw. Sizes are in units; `scale` makes them pixels.

export type Shape = "story" | "square" | "wide";
export const SHAPES: Record<Shape, { width: number; height: number; scale: number }> = {
  story: { width: 360, height: 640, scale: 3 },
  square: { width: 540, height: 540, scale: 2 },
  wide: { width: 640, height: 360, scale: 3 },
};

const FONT = '"Twemoji Country Flags", "Geist Variable", sans-serif';
const LOGO = new Path2D(
  "M0 21.4821C10.2275 21.4821 18.5187 29.7726 18.5189 40C8.29146 40 0.000269965 31.7095 0 21.4821ZM40 21.4821C39.9997 31.7093 31.7093 39.9998 21.4821 40C21.4823 29.7727 29.7727 21.4823 40 21.4821ZM18.5189 0C18.5189 10.2276 10.2276 18.5189 0 18.5189C0 8.2913 8.2913 0 18.5189 0ZM21.4821 0C31.7095 0.000236235 40 8.29144 40 18.5189C29.7726 18.5187 21.4821 10.2275 21.4821 0Z",
);

export type Look = {
  card: string;
  ink: string;
  muted: string;
  well: string;
  green: string;
  orange: string;
  primary: string;
  /** Text on green and orange. */
  onColor: string;
};

/** The colors of the theme that is on now. */
export function readLook(): Look {
  const css = getComputedStyle(document.documentElement);
  const get = (name: string) => css.getPropertyValue(name).trim();
  return {
    card: get("--card"),
    ink: get("--foreground"),
    muted: get("--muted-foreground"),
    well: get("--muted"),
    green: get("--chart-1"),
    orange: get("--chart-2"),
    primary: get("--primary"),
    onColor: "#14260a",
  };
}

export type Icons = ReadonlyMap<string, HTMLImageElement>;
const icons = new Map<string, Promise<HTMLImageElement | null>>();

function loadIcon(app: string) {
  let icon = icons.get(app);
  if (!icon) {
    icon = (async () => {
      const file = await getProcessIcon(app, "");
      if (!file) return null;
      const image = new Image();
      // Without this the canvas could be shown but not saved.
      image.crossOrigin = "anonymous";
      image.src = convertFileSrc(file);
      await image.decode();
      return image;
    })().catch(() => null);
    icons.set(app, icon);
  }
  return icon;
}

/** Fonts and app icons the cards need. Drawing itself never waits. */
export async function prepare(cards: readonly Card[]): Promise<Icons> {
  const apps = new Set<string>();
  for (const card of cards) {
    if (card.visual?.kind === "icon") apps.add(card.visual.app);
    for (const row of card.rows ?? []) if (row.app) apps.add(row.app);
  }
  const loaded = new Map<string, HTMLImageElement>();
  await Promise.all([
    ...["400", "500", "600"].map((weight) => document.fonts.load(`${weight} 20px "Geist Variable"`).catch(() => [])),
    ...[...apps].map(async (app) => {
      const image = await loadIcon(app);
      if (image) loaded.set(app, image);
    }),
  ]);
  return loaded;
}

type Box = { x: number; y: number; width: number; height: number };
type Paint = { ctx: CanvasRenderingContext2D; look: Look; icons: Icons; ink: string; muted: string; plain: boolean };

export type DrawOptions = {
  look: Look;
  icons: Icons;
  /** Steps at the top, only on screen. */
  progress?: { index: number; count: number };
};

/** Draws into `width` x `height` units; the canvas is already scaled. */
export function drawCard(
  ctx: CanvasRenderingContext2D,
  card: Card,
  { width, height }: { width: number; height: number },
  { look, icons, progress }: DrawOptions,
) {
  const plain = card.tone === "plain";
  const ink = plain ? look.ink : look.onColor;
  const paint: Paint = { ctx, look, icons, ink, muted: plain ? look.muted : look.onColor, plain };
  ctx.save();
  ctx.direction = "ltr";
  ctx.textBaseline = "alphabetic";
  ctx.fillStyle = plain ? look.card : card.tone === "green" ? look.primary : look.orange;
  ctx.fillRect(0, 0, width, height);

  const pad = 28;
  let top = pad;
  if (progress) {
    const gap = 4;
    const step = (width - pad * 2 - gap * (progress.count - 1)) / progress.count;
    for (let i = 0; i < progress.count; i++) {
      ctx.globalAlpha = i <= progress.index ? 1 : 0.25;
      bar(paint, pad + i * (step + gap), top, step, 3, 1.5, ink);
    }
    ctx.globalAlpha = 1;
    top += 13;
  }
  text(paint, "Zeytun", pad, top + 11, { size: 13, weight: 500 });
  text(paint, card.period, width - pad, top + 11, { size: 13, color: paint.muted, align: "right" });
  top += 30;

  const box = { x: pad, y: top, width: width - pad * 2, height: height - pad - top };
  if (height > width) drawTall(paint, card, box);
  else drawWide(paint, card, box);
  ctx.restore();
}

/** One column, for phones. */
function drawTall(paint: Paint, card: Card, box: Box) {
  const bottom = box.y + box.height;
  let end = bottom;
  if (card.caption) end = writeUp(paint, card.caption, box.x, end, box.width, 15) - 14;
  if (card.rows?.length) end = rows(paint, card.rows, { ...box, height: end - box.y }) - 14;

  let y = box.y;
  if (card.kicker) y = kicker(paint, card.kicker, box.x, y);
  const centered = card.visual?.kind === "logo" || card.visual?.kind === "icon";
  if (centered || card.id === "site") {
    // These cards are mostly a name: it sits low, the picture above it.
    const heading = measureHeading(paint, card, box.width, 54);
    const start = Math.max(y + (centered ? 124 : 20), end - heading - (card.rows ? (card.id === "site" ? 110 : 26) : 0));
    writeHeading(paint, card, box.x, start, box.width, 54);
    if (centered) picture(paint, card.visual!, { x: box.x, y: y + 20, width: box.width, height: start - y - 44 });
    return;
  }
  y = writeHeading(paint, card, box.x, y, box.width, 60);
  if (card.visual) picture(paint, card.visual, { x: box.x, y: y + 22, width: box.width, height: end - y - 30 });
}

/** Words on the left, the picture on the right. */
function drawWide(paint: Paint, card: Card, box: Box) {
  const gap = 32;
  const left = { ...box, width: (box.width - gap) * 0.5 };
  const right = { ...box, x: box.x + left.width + gap, width: box.width - left.width - gap };
  if (card.caption) writeUp(paint, card.caption, left.x, box.y + box.height, left.width, 15);
  let y = left.y;
  if (card.kicker) y = kicker(paint, card.kicker, left.x, y);
  writeHeading(paint, card, left.x, y + 4, left.width, 48);
  let end = box.y + box.height;
  if (card.rows?.length) end = rows(paint, card.rows, right) - 16;
  if (card.visual) picture(paint, card.visual, { ...right, height: end - right.y });
}

// ---- Words ----

type Style = { size: number; weight?: 400 | 500 | 600; color?: string; align?: CanvasTextAlign };

function use({ ctx, ink }: Paint, { size, weight = 400, color, align = "left" }: Style) {
  ctx.font = `${weight} ${size}px ${FONT}`;
  ctx.fillStyle = color ?? ink;
  ctx.textAlign = align;
}

function text(paint: Paint, value: string, x: number, y: number, style: Style) {
  use(paint, style);
  paint.ctx.fillText(value, x, y);
}

/** Cut with "…" when there is no room. Needs the font to be set. */
function cut(ctx: CanvasRenderingContext2D, value: string, width: number): string {
  if (ctx.measureText(value).width <= width) return value;
  const letters = Array.from(value);
  while (letters.length > 1 && ctx.measureText(`${letters.join("")}…`).width > width) letters.pop();
  return `${letters.join("").trimEnd()}…`;
}

function wrap(ctx: CanvasRenderingContext2D, value: string, width: number): string[] {
  const lines: string[] = [];
  // A website breaks before a dot: "youtube" / ".com".
  const words = value.includes(" ") ? value.split(" ").map((word) => ` ${word}`) : value.split(/(?=\.)/);
  for (const word of words) {
    const last = lines[lines.length - 1];
    if (last !== undefined && ctx.measureText(last + word).width <= width) lines[lines.length - 1] = last + word;
    else lines.push(word.trimStart());
  }
  return lines;
}

/** The biggest size, from `most` down, at which the words fit in 3 lines. */
function fit(paint: Paint, value: string, width: number, most: number) {
  for (let size = most; ; size -= 2) {
    use(paint, { size, weight: 600 });
    const lines = wrap(paint.ctx, value, width);
    const fits = lines.length <= 3 && lines.every((line) => paint.ctx.measureText(line).width <= width);
    if (fits || size <= 22) {
      return { size, lines: lines.slice(0, 3).map((line) => cut(paint.ctx, line, width)) };
    }
  }
}

const NOTE = 15;
function noteLines(paint: Paint, card: Card, width: number) {
  if (!card.note) return [];
  use(paint, { size: NOTE });
  return wrap(paint.ctx, card.note, width);
}

/** Words that are long need a smaller size than a number or a name. */
const headingSize = (card: Card, most: number) => (card.title.length > 24 ? Math.min(most, 36) : most);

function measureHeading(paint: Paint, card: Card, width: number, most: number): number {
  const title = fit(paint, card.title, width, headingSize(card, most));
  const note = noteLines(paint, card, width);
  return title.lines.length * title.size * 1.02 + (note.length ? 12 + note.length * NOTE * 1.35 : 0);
}

function writeHeading(paint: Paint, card: Card, x: number, y: number, width: number, most: number): number {
  const title = fit(paint, card.title, width, headingSize(card, most));
  // Big letters stand a little inside their own box.
  const edge = title.size * 0.04;
  for (const value of title.lines) {
    y += title.size * 1.02;
    text(paint, value, x - edge, y - title.size * 0.2, { size: title.size, weight: 600 });
  }
  const note = noteLines(paint, card, width);
  if (note.length) y += 12;
  for (const value of note) {
    y += NOTE * 1.35;
    text(paint, value, x, y - 5, { size: NOTE, color: paint.muted });
  }
  return y;
}

function kicker(paint: Paint, value: string, x: number, y: number): number {
  text(paint, value, x, y + 15, { size: 16, color: paint.muted });
  return y + 26;
}

/** Writes lines that end at `bottom`; returns where they begin. */
function writeUp(paint: Paint, value: string, x: number, bottom: number, width: number, size: number): number {
  use(paint, { size, weight: 500 });
  const lines = wrap(paint.ctx, value, width);
  const height = size * 1.35;
  lines.forEach((words, i) =>
    text(paint, words, x, bottom - (lines.length - 1 - i) * height - 3, { size, weight: 500 }),
  );
  return bottom - lines.length * height;
}

const ROW = 30;
function rows(paint: Paint, list: CardRow[], box: Box): number {
  const start = box.y + box.height - list.length * ROW;
  list.forEach((row, i) => {
    const middle = start + i * ROW + ROW / 2;
    let x = box.x;
    const icon = row.app ? paint.icons.get(row.app) : undefined;
    if (icon) paint.ctx.drawImage(icon, x, middle - 9, 18, 18);
    if (row.dot) disc(paint, x + 4, middle, 4, shade(paint, row.dot.direct, row.dot.step));
    x += row.app ? 28 : row.dot ? 18 : 0;
    use(paint, { size: 14, weight: 500 });
    const valueWidth = paint.ctx.measureText(row.value).width;
    text(paint, cut(paint.ctx, row.label, box.x + box.width - valueWidth - 12 - x), x, middle + 5, { size: 14, weight: 500 });
    text(paint, row.value, box.x + box.width, middle + 5, { size: 14, color: paint.muted, align: "right" });
  });
  return start;
}

// ---- Pictures ----

function bar({ ctx }: Paint, x: number, y: number, width: number, height: number, radius: number, color: string) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.roundRect(x, y, width, height, Math.min(radius, width / 2, Math.max(0, height / 2)));
  ctx.fill();
}

function disc({ ctx }: Paint, x: number, y: number, radius: number, color: string) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.arc(x, y, radius, 0, Math.PI * 2);
  ctx.fill();
}

/** Several groups share the green; the later ones are lighter. */
function shade({ look }: Paint, direct: boolean, step: number): string {
  const [r, g, b] = rgb(direct ? look.orange : look.green);
  const [r2, g2, b2] = rgb(look.well);
  const part = Math.max(0.35, 1 - step * 0.3);
  const mix = (a: number, c: number) => Math.round(a * part + c * (1 - part));
  return `rgb(${mix(r, r2)}, ${mix(g, g2)}, ${mix(b, b2)})`;
}
const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

function picture(paint: Paint, visual: CardVisual, box: Box) {
  const { ctx, look } = paint;
  if (box.height < 20) return;
  const middle = { x: box.x + box.width / 2, y: box.y + box.height / 2 };

  if (visual.kind === "logo" || visual.kind === "icon") {
    const size = Math.min(112, box.height, box.width);
    const icon = visual.kind === "icon" ? paint.icons.get(visual.app) : undefined;
    const y = middle.y - size / 2;
    if (icon) {
      ctx.drawImage(icon, box.x, y, size, size);
      return;
    }
    ctx.save();
    ctx.translate(box.x, y);
    ctx.scale(size / 40, size / 40);
    ctx.fillStyle = paint.ink;
    ctx.fill(LOGO);
    ctx.restore();
    return;
  }

  if (visual.kind === "bars") {
    const height = Math.min(box.height - 22, 230);
    const base = box.y + box.height - 22;
    const most = Math.max(1, ...visual.values);
    const step = box.width / visual.values.length;
    const gap = Math.min(6, step * 0.28);
    visual.values.forEach((value, i) => {
      const tall = Math.max(3, (value / most) * height);
      ctx.globalAlpha = i === visual.best ? 1 : 0.4;
      bar(paint, box.x + i * step + gap / 2, base - tall, step - gap, tall, 5, look.green);
    });
    ctx.globalAlpha = 1;
    text(paint, visual.from, box.x, base + 18, { size: 12, color: paint.muted });
    text(paint, visual.to, box.x + box.width, base + 18, { size: 12, color: paint.muted, align: "right" });
    return;
  }

  if (visual.kind === "clock") {
    const outer = Math.min(box.width, box.height, 250) / 2;
    const inner = outer * 0.56;
    const most = Math.max(1, ...visual.hours);
    ctx.lineCap = "round";
    ctx.lineWidth = outer * 0.075;
    ctx.strokeStyle = look.green;
    visual.hours.forEach((value, hour) => {
      const angle = (hour / 24) * Math.PI * 2 - Math.PI / 2;
      const end = inner + (outer - inner) * (0.12 + 0.88 * (value / most)) - ctx.lineWidth / 2;
      ctx.globalAlpha = value >= most * 0.75 ? 1 : 0.4;
      ctx.beginPath();
      ctx.moveTo(middle.x + Math.cos(angle) * inner, middle.y + Math.sin(angle) * inner);
      ctx.lineTo(middle.x + Math.cos(angle) * end, middle.y + Math.sin(angle) * end);
      ctx.stroke();
    });
    ctx.globalAlpha = 1;
    const size = outer * 0.29;
    text(paint, `${String(visual.best).padStart(2, "0")}:00`, middle.x, middle.y + size * 0.36, {
      size,
      weight: 600,
      align: "center",
    });
    return;
  }

  if (visual.kind === "donut") {
    const width = 24;
    const radius = (Math.min(box.width, box.height, 230) - width) / 2;
    if (radius <= width) return;
    ctx.lineWidth = width;
    const arc = (from: number, to: number, color: string) => {
      ctx.strokeStyle = color;
      ctx.beginPath();
      ctx.arc(middle.x, middle.y, radius, from, to);
      ctx.stroke();
    };
    if (visual.parts.length === 1) {
      arc(0, Math.PI * 2, shade(paint, visual.parts[0].direct, 0));
      return;
    }
    ctx.lineCap = "round";
    // Round ends reach half a line further, so they need room.
    const gap = (width + 6) / radius;
    const turns = shareRoom(visual.parts.map((part) => part.bytes), Math.PI * 2, gap + 0.02);
    let from = -Math.PI / 2;
    turns.forEach((turn, i) => {
      const { direct } = visual.parts[i];
      arc(from + gap / 2, from + turn - gap / 2, shade(paint, direct, direct ? 0 : i));
      from += turn;
    });
    return;
  }

  if (visual.kind === "facts") {
    // Two columns when one would be too tight.
    const single = box.height / visual.rows.length >= 50;
    const perColumn = single ? visual.rows.length : Math.ceil(visual.rows.length / 2);
    const step = Math.min(66, box.height / perColumn);
    const columnWidth = single ? box.width : (box.width - 16) / 2;
    const y0 = box.y + (box.height - step * perColumn) / 2;
    visual.rows.forEach((row, i) => {
      const x = box.x + (single ? 0 : Math.floor(i / perColumn) * (columnWidth + 16));
      const y = y0 + (i % perColumn) * step;
      text(paint, row.label, x, y + 14, { size: 13, weight: 500 });
      const size = Math.min(single ? 30 : 22, step * 0.5);
      use(paint, { size, weight: 600 });
      text(paint, cut(ctx, row.value, columnWidth), x, y + 17 + size * 0.95, { size, weight: 600 });
    });
    return;
  }

  const base = box.y + box.height - 24;
  const height = Math.min(base - box.y, 190);
  const most = Math.max(1, ...visual.values);
  const step = box.width / Math.max(1, visual.values.length - 1);
  const path = line<number>()
    .x((_, i) => box.x + i * step)
    .y((value) => base - (value / most) * (height - 6))
    .curve(curveMonotoneX)(visual.values);
  if (path) {
    const curve = new Path2D(path);
    const area = new Path2D(`${path} L${box.x + box.width},${base} L${box.x},${base} Z`);
    ctx.globalAlpha = 0.18;
    ctx.fillStyle = look.green;
    ctx.fill(area);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = look.green;
    ctx.lineWidth = 2.5;
    ctx.lineJoin = "round";
    ctx.stroke(curve);
  }
  text(paint, visual.from, box.x, base + 20, { size: 12, color: paint.muted });
  text(paint, visual.to, box.x + box.width, base + 20, { size: 12, color: paint.muted, align: "right" });
}

/** The card as a PNG, in base64. */
export async function cardImage(card: Card, shape: Shape): Promise<string> {
  const { width, height, scale } = SHAPES[shape];
  const draw = (icons: Icons) => {
    const canvas = document.createElement("canvas");
    canvas.width = width * scale;
    canvas.height = height * scale;
    const ctx = canvas.getContext("2d")!;
    ctx.scale(scale, scale);
    drawCard(ctx, card, { width, height }, { look: readLook(), icons });
    return canvas.toDataURL("image/png").split(",")[1];
  };
  const icons = await prepare([card]);
  try {
    return draw(icons);
  } catch (error) {
    // An icon the web view won't let us read back; better without icons than nothing.
    console.error("Failed to draw app icons into the image:", error);
    return draw(new Map());
  }
}
