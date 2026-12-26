import { encode } from "uqr";
import { describe, expect, it } from "vitest";
import { qrArt, qrSvg } from "./qr";

const count = (path: string) => path.split("M").length - 1;

describe("qrArt", () => {
  it.each(["https://example.com/sub", `vless://${"a1b2".repeat(90)}`])("keeps every dot outside the eyes and the logo", (link) => {
    const art = qrArt(link);
    const { size, data } = encode(link, { ecc: link.length <= 150 ? "Q" : "M", boostEcc: true, border: 0 });
    const hole = Math.floor((size * 0.22) / 2) * 2 + 1;
    const from = (size - hole) / 2;
    let dots = 0;
    let hidden = 0;
    data.forEach((row, y) =>
      row.forEach((on, x) => {
        const inEye = (x < 7 && y < 7) || (x >= size - 7 && y < 7) || (x < 7 && y >= size - 7);
        const inLogo = x >= from && x < from + hole && y >= from && y < from + hole;
        if (inLogo) hidden++;
        if (on && !inEye && !inLogo) dots++;
      }),
    );
    expect(art.rings.reduce((sum, ring) => sum + count(ring), 0)).toBe(dots);
    // Level M repairs 15%; stay far below it.
    expect(hidden / size ** 2).toBeLessThan(0.07);
  });

  it("throws for a text no code can hold, and draws a file otherwise", () => {
    expect(() => qrArt("x".repeat(5000))).toThrow();
    expect(qrSvg(qrArt("a"), 512)).toMatch(/^<svg xmlns.*width="512".*<\/svg>$/);
  });
});
