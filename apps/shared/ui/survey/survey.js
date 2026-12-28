// Relevé guidé (S14.19) : mise en forme du croquis et de la saisie, sans interface ni règle. Les
// positions, l'écart et la lecture des longueurs viennent du cœur (`survey.list`, `survey.interpret`).

/** Largeurs proposées d'office, en mm. */
export const WIDTHS = { door: 830, window: 1200 };

/** En dessous, une longueur est à confirmer ; au-dessus de l'autre, elle est refusée. En mm. */
export const TINY_MM = 100;
export const MAX_MM = 100_000;

/** Temps sans changement avant qu'un mot dicté agisse, en ms. */
export const SPOKEN_MS = 500;

/** Longueur `mm` telle qu'on la taperait dans l'unité du relevé (`m` ou `ft`). */
export const typed = (mm, unit, language) =>
  new Intl.NumberFormat(language, { maximumFractionDigits: 3, useGrouping: false }).format(mm / (unit === "ft" ? 304.8 : 1000));

/** `text` ne porte pas d'unité : celle du champ s'applique. */
export const bare = (text) => !/\p{L}/u.test(String(text ?? ""));

/** Distance vide ou nulle : l'ouverture commence à l'angle. */
export const none = (text) => /^\s*(0+([.,]0*)?\s*\p{L}*)?\s*$/u.test(String(text ?? ""));

/** Marge autour du croquis, en part de sa plus grande dimension. */
const MARGIN = 0.12;

/** Croquis d'un relevé : cadre SVG (y vers le bas), trait de chaque mur, dernier mur en évidence,
 *  ouvertures, et rappel jusqu'au point de départ tant que le tour n'est pas fermé. */
export function sketch(survey) {
  const flip = ([x, y]) => [x, -y];
  const walls = (survey?.walls ?? []).map((w, i, all) => {
    const [a, b] = [flip(w.start), flip(w.end)];
    const at = (d) => [0, 1].map((k) => a[k] + ((b[k] - a[k]) * d) / w.length_mm);
    const openings = (w.openings ?? []).map((o) => ({ kind: o.kind, a: at(o.offset_mm), b: at(o.offset_mm + o.width_mm) }));
    return { a, b, openings, current: i === all.length - 1, length_mm: w.length_mm, photos: w.photos?.length ?? 0 };
  });
  if (!walls.length) return null;
  const pts = walls.flatMap((w) => [w.a, w.b]);
  const [xs, ys] = [0, 1].map((k) => pts.map((p) => p[k]));
  const [left, top] = [Math.min(...xs), Math.min(...ys)];
  const size = Math.max(Math.max(...xs) - left, Math.max(...ys) - top, 1);
  const m = size * MARGIN;
  const box = [left - m, top - m, Math.max(...xs) - left + 2 * m, Math.max(...ys) - top + 2 * m];
  const last = walls.at(-1).b;
  return { box, size, walls, start: walls[0].a, back: survey.closure_gap_mm > survey.limit_mm ? [last, walls[0].a] : null };
}

/** Flèche au milieu du mur `w`, dans le sens du parcours : pointe et ailes. */
export function arrow(w, size) {
  const d = [w.b[0] - w.a[0], w.b[1] - w.a[1]];
  const l = Math.hypot(...d) || 1;
  const u = d.map((v) => (v / l) * size * 0.05);
  const m = [(w.a[0] + w.b[0]) / 2, (w.a[1] + w.b[1]) / 2];
  const tip = [m[0] + u[0], m[1] + u[1]];
  return [[m[0] - u[0] - u[1], m[1] - u[1] + u[0]], tip, [m[0] - u[0] + u[1], m[1] - u[1] - u[0]]];
}

export const points = (list) => list.map((p) => p.map((v) => Math.round(v * 10) / 10).join(",")).join(" ");
