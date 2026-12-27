// Lignes de hauteurs différentes (ticket #736).
import { describe, it, expect } from "vitest";
import { rowAt, rowTops } from "../../../shared/ui/virtual_rows.js";

describe("lignes de hauteurs différentes", () => {
  it("pose chaque ligne sous la précédente", () => {
    expect(rowTops([26, 58, 26])).toEqual([0, 26, 84, 110]);
    expect(rowTops([26, 58], 1.5)).toEqual([0, 39, 126]);
    expect(rowTops([])).toEqual([0]);
  });

  it("retrouve la ligne sous une hauteur", () => {
    const tops = rowTops([26, 58, 26]);
    expect([0, 25, 26, 83, 84, 109, 500].map((y) => rowAt(tops, y))).toEqual([0, 0, 1, 1, 2, 2, 2]);
    expect(rowAt(rowTops([]), 40)).toBe(0);
  });
});
