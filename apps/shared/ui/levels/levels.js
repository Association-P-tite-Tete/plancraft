// Panneau Niveaux et calques (S24.6) : calculs purs, sans appel de commande. Le panneau appelle
// les commandes `level.*`, `layer.*`, `view.set_ghost_level` et `object.set_layer` (INV-1) ;
// ici seulement l'ordre d'affichage, l'altitude proposée et la lecture des longueurs saisies.

/** Niveaux du plus haut au plus bas (REQ-01) ; `level.list` les rend par altitude croissante. */
export function sortDesc(levels) {
  return [...(levels ?? [])].sort((a, b) => b.elevation - a.elevation);
}

/**
 * Niveau ajouté au-dessus ou en dessous de `chosen` (REQ-03) : hauteur d'étage et plancher
 * repris du niveau choisi. Au-dessus, altitude = altitude du choisi + hauteur sous plafond du
 * choisi + plancher du niveau ajouté (décision de la story) ; en dessous, altitude = altitude du
 * choisi moins la hauteur d'étage du niveau ajouté.
 */
export function propose(chosen, where) {
  const storey_height = chosen.storey_height;
  const floor_thickness = chosen.floor_thickness;
  const elevation =
    where === "above"
      ? chosen.elevation + chosen.clear_height + floor_thickness
      : chosen.elevation - storey_height;
  const kind = where === "above" ? "storey" : elevation < 0 ? "basement" : "storey";
  return { elevation, storey_height, floor_thickness, kind };
}

const LENGTH = /^\s*(\d+(?:[.,]\d+)?)\s*(mm|cm|m)?\s*$/i;
const FACTOR = { mm: 1, cm: 10, m: 1000 };

/**
 * Longueur saisie en mm, ou `null` (REQ-12) : nombre à virgule ou à point, unité facultative
 * `mm`, `cm` ou `m` (mètres par défaut, comme l'affichage). Mêmes règles que la saisie de la
 * barre de commande (`parse_length`). Zéro, négatif ou texte : refusé.
 */
export function parseLength(text, unit = "m") {
  const m = LENGTH.exec(String(text ?? ""));
  if (!m) return null;
  const v = Number(m[1].replace(",", ".")) * FACTOR[(m[2] ?? unit).toLowerCase()];
  return Number.isFinite(v) && v > 0 ? Math.round(v * 1000) / 1000 : null;
}

/** Altitude saisie en mm (peut être nulle ou négative), ou `null`. */
export function parseElevation(text, unit = "m") {
  const s = String(text ?? "").trim();
  const neg = /^[-−]/.test(s);
  const body = neg ? s.slice(1) : s;
  if (/^\s*0+(?:[.,]0+)?\s*(mm|cm|m)?\s*$/i.test(body)) return 0;
  const v = parseLength(body, unit);
  return v === null ? null : neg ? -v : v;
}

/** Longueur en mètres dans la langue de l'interface (`2,60`). */
export function meters(mm, lang = "fr") {
  return new Intl.NumberFormat(lang, { minimumFractionDigits: 2, maximumFractionDigits: 3 }).format(mm / 1000);
}

/** Voisins du niveau `id` dans la liste triée par altitude croissante. */
export function neighbours(levels, id) {
  const asc = [...(levels ?? [])].sort((a, b) => a.elevation - b.elevation);
  const i = asc.findIndex((l) => l.level_id === id);
  return { below: i > 0 ? asc[i - 1] : null, above: i >= 0 && i < asc.length - 1 ? asc[i + 1] : null };
}

/** Choix du fantôme affiché (`none`, `below`, `above`) d'après `view.get` de la vue plan. */
export function ghostChoice(view, levels, active) {
  const g = view?.ghost ?? null;
  if (!g) return "none";
  if (g === "below" || g === "above") return g;
  const n = neighbours(levels, active);
  if (n.below?.level_id === g) return "below";
  if (n.above?.level_id === g) return "above";
  return "none";
}

/** Calque visible dans la vue `view` (REQ-09). */
export const visibleIn = (layer, view = "plan") => !(layer.hidden_in ?? []).includes(view);

/** Textes d'un avertissement de toiture (`levels.roof.notices`), un par ligne. */
export function noticeLines(notice) {
  const codes = notice?.warnings ?? [];
  return codes
    .filter((c) => c !== "roof_simplified" || !codes.includes("roof_sides_ignored"))
    .map((c) => `levels-notice-${c.replaceAll("_", "-")}`);
}
