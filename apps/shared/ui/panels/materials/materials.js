// Panneau Matériaux (S24.14) : calculs purs sur les sorties de `material.list` et
// `material.areas`, sans appel de commande.

/** Texte sans accents ni casse, pour la recherche. */
export function fold(s) {
  return String(s ?? "")
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();
}

/**
 * Groupes affichés (REQ-01) : matériaux du projet puis de la bibliothèque, chacun par famille,
 * familles dans l'ordre de `families`. Avec au moins 2 caractères, filtre sur le nom traduit
 * et le nom de la famille (REQ-02).
 */
export function groups(list, query = "") {
  const names = new Map((list?.families ?? []).map((f) => [f.family, f.name]));
  const order = [...names.keys()];
  const q = fold(query).trim();
  const keep = (m) => q.length < 2 || fold(m.name).includes(q) || fold(names.get(m.family) ?? m.family).includes(q);
  const out = [];
  for (const origin of ["project", "builtin"]) {
    const mine = (list?.materials ?? []).filter((m) => (origin === "project" ? m.origin === "project" : m.origin !== "project") && keep(m));
    const fams = [...new Set(mine.map((m) => m.family))].sort((a, b) => rank(order, a) - rank(order, b));
    for (const family of fams) {
      out.push({ origin, family, name: names.get(family) ?? family, materials: mine.filter((m) => m.family === family) });
    }
  }
  return out;
}

const rank = (order, f) => {
  const i = order.indexOf(f);
  return i < 0 ? order.length : i;
};

/** Surface par matériau (REQ-08) : `{material_id: m²}`. */
export function areas(out) {
  return Object.fromEntries((out?.materials ?? []).map((a) => [a.material_id, a.area_m2]));
}

/** Surface à deux décimales dans la langue de l'interface (`12,35`), unité par la clé
 * `material-panel-area`. */
export function m2(value, lang = "fr") {
  return new Intl.NumberFormat(lang, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(value);
}

/** Matériau courant : celui du pinceau actif (`tool.get`), sinon aucun. */
export function current(tool) {
  return tool?.tool === "brush" ? (tool.params?.material_id ?? null) : null;
}
