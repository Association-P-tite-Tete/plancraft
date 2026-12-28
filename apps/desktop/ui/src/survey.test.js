// Relevé guidé (S14.19) : croquis tiré de `survey.list`.
import { describe, expect, it } from "vitest";
import { arrow, bare, none, points, sketch, typed } from "../../../shared/ui/survey/survey.js";

const wall = (start, end, more = {}) => ({ start, end, length_mm: Math.hypot(end[0] - start[0], end[1] - start[1]), angle_deg: 90, ...more });
const survey = {
  walls: [
    wall([0, 0], [3200, 0]),
    wall([3200, 0], [3200, -2570], { openings: [{ kind: "door", offset_mm: 400, width_mm: 830 }], photos: ["aa"] }),
  ],
  closure_gap_mm: 4104.3,
  limit_mm: 20,
};

describe("longueurs tapées", () => {
  it("largeur proposée dans l'unité du champ", () => {
    expect(typed(830, "m", "fr")).toBe("0,83");
    expect(typed(1200, "m", "en")).toBe("1.2");
    expect(typed(830, "ft", "en")).toBe("2.723");
  });
  it("une unité dans le texte remplace celle du champ", () => {
    expect(["", "3,20", "3 m 20", "320 cm"].map(bare)).toEqual([true, true, false, false]);
    expect(["", "0", "0,00", "0 m", "0,40", "10"].map(none)).toEqual([true, true, true, true, false, false]);
  });
});

describe("croquis du relevé", () => {
  it("rien à dessiner sans mesure", () => {
    expect(sketch(null)).toBeNull();
    expect(sketch({ walls: [] })).toBeNull();
  });
  it("REQ-03 : un trait par mur, le dernier en évidence, y vers le bas", () => {
    const s = sketch(survey);
    expect(s.walls.map((w) => w.current)).toEqual([false, true]);
    expect(s.walls[1].b).toEqual([3200, 2570]);
    expect(s.walls[1].openings[0]).toEqual({ kind: "door", a: [3200, 400], b: [3200, 1230] });
    expect(s.box[2]).toBeGreaterThan(3200);
    expect(s.back).toEqual([[3200, 2570], [0, -0]]);
  });
  it("tour fermé : plus de rappel jusqu'au départ", () => {
    expect(sketch({ ...survey, closure_gap_mm: 12 }).back).toBeNull();
  });
  it("flèche dans le sens du parcours", () => {
    const [, tip] = arrow({ a: [0, 0], b: [1000, 0] }, 1000);
    expect(tip).toEqual([550, 0]);
    expect(points([[0, 1.234], [5, 6]])).toBe("0,1.2 5,6");
  });
});
