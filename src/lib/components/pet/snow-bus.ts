// Lets others stir the snow: the pet's jets blow it aside as it comes down,
// landing throws up a puff, and something can add to it ("add": strength is
// how much, in px²). Falling flakes "dust" it: they add only up to a little
// above its usual depth. Positions are window (client) x.

type Stir = { kind: "blow" | "puff" | "add" | "dust"; clientX: number; strength: number };
const listeners = new Set<(stir: Stir) => void>();

export function onStir(listener: (stir: Stir) => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function stirSnow(kind: Stir["kind"], clientX: number, strength = 1) {
  for (const listener of listeners) listener({ kind, clientX, strength });
}

// Snowballs can hit the pet while it sits. It tells the snow where it is.
type PetTarget = { rect: () => DOMRect | null; bonk: () => void };
let target: PetTarget | null = null;

export function setPetTarget(next: PetTarget): () => void {
  target = next;
  return () => {
    if (target === next) target = null;
  };
}

export const petTarget = () => target;
