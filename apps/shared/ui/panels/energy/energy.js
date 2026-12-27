// Panneau Énergie (S24.20) : lignes des tableaux Thermique et Ventilation, d'après les sorties de
// `thermal.report`, `thermal.check` et `ventilation.check`. Aucun seuil ni calcul propre (INV-7).

/** Clé de traduction d'un identifiant à tirets bas. */
export const dashed = (s) => String(s).replaceAll("_", "-");

/** Règles que les contrôles signalent comme non vérifiées. */
export function unverified(...checks) {
  return new Set(
    checks.flatMap((c) => c?.warnings ?? []).filter((w) => w.code === "rule_unverified").map((w) => w.params?.rule_id),
  );
}

/**
 * Pièces par identifiant : nom, et ce qui distingue deux pièces de même nom. `levels` : niveaux du
 * projet, nommés si les pièces en occupent plusieurs ; `lots` : lots de `lot.report`, s'il y en a
 * plusieurs. `lotName` met un numéro de lot en mots.
 */
export function roomPlaces(list, levels = [], lots = [], lotName = (n) => n) {
  const rooms = list?.rooms ?? [];
  const several = new Set(rooms.map((r) => r.level_id)).size > 1;
  const lot = {};
  if (lots.length > 1) {
    for (const l of lots) for (const v of l.levels) for (const r of v.rooms) lot[r.room_id] = lotName(l.number);
  }
  return Object.fromEntries(
    rooms.map((r) => {
      const level = several ? levels.find((l) => l.level_id === r.level_id)?.name : null;
      return [r.room_id, [r.name, level, lot[r.room_id]].filter(Boolean).join(" · ")];
    }),
  );
}

/** Ce qui manque à une ligne : la clé de la phrase qui dit quoi saisir. */
function lacks(kind, x) {
  if (kind === "window") return "energy-missing-uw";
  if (kind === "roof") return "energy-missing-roof";
  const layers = x.layers ?? [];
  return !layers.length || layers.some((l) => !l.material_id) ? "energy-missing-type" : "energy-missing-material";
}

/**
 * Lignes du tableau Thermique : une par paroi, plancher ou menuiserie du rapport, dans l'ordre de
 * `lines` de `thermal.check`, qui donne à chacune son état : `gap`, `missing`, `review`, `ok`,
 * `existing`, `no_rule` ; `none` sans contrôle.
 */
export function thermalRows(report, check, names) {
  const rows = [];
  const add = (id, label, kind, x, u, pick = id) => {
    // Rapports lus de part et d'autre d'une modification : la ligne attend la relecture.
    const at = check?.lines?.[rows.length];
    const line = at?.object_id === id && at.room_id === x.room_id ? at : null;
    const known = line?.state ?? "none";
    const state = x.thermal_data_missing && ["none", "existing"].includes(known) ? "missing" : known;
    rows.push({
      key: `${rows.length}|${id}`,
      id,
      pick,
      label,
      level_id: x.level_id,
      room: names[x.room_id] ?? "",
      boundary: x.boundary ?? null,
      area_mm2: x.area_mm2,
      u: u ?? null,
      gaps: line?.gaps ?? [],
      reasons: line?.reasons ?? [],
      rule_ids: line?.rule_id ? [line.rule_id] : [],
      // À côté d'un écart ou d'un motif d'examen, la donnée absente reste à dire.
      missing: state === "missing" || (["gap", "review"].includes(state) && x.thermal_data_missing) ? lacks(kind, x) : null,
      state,
    });
  };
  for (const w of report?.walls ?? []) add(w.wall_id, "energy-row-wall", "wall", w, w.u_w_m2k);
  for (const f of report?.floors ?? []) {
    const id = f.slab_id ?? f.roof_id ?? f.ceiling_id ?? f.room_id;
    // Un faux plafond ne se choisit pas dans la vue : sa pièce montre ses réglages.
    add(id, `energy-row-${dashed(f.kind)}`, f.kind === "roof" ? "roof" : "floor", f, f.u_w_m2k, f.slab_id ?? f.roof_id ?? f.room_id);
  }
  for (const o of report?.windows ?? []) {
    add(o.opening_id, o.roof_id ? "energy-row-roof-window" : `opening-kind-${dashed(o.kind)}`, "window", o, o.uw);
  }
  return rows;
}

/**
 * Avertissements des rapports donnés, une seule fois chacun, avec une clé stable. Une donnée
 * manquante se lit sur sa ligne ; une règle non vérifiée aussi, si `shown` la contient.
 */
export function reportNotes(shown, ...reports) {
  const notes = new Map();
  for (const w of reports.flatMap((r) => r?.warnings ?? [])) {
    if (w.code === "thermal_data_missing") continue;
    if (w.code === "rule_unverified" && shown.has(w.params?.rule_id)) continue;
    notes.set(`${w.code}|${JSON.stringify(w.params ?? {})}`, w);
  }
  return [...notes].map(([key, w]) => ({ ...w, key }));
}

/** Lignes de texte que prend `text` dans `px` pixels ; la liste donne la même hauteur à toutes. */
export const textLines = (text, px) => Math.max(1, Math.ceil((text.length * CHAR_PX) / Math.max(px, CHAR_PX)));
// Largeur moyenne d'un caractère du tableau, arrondie au-dessus : mieux vaut un blanc qu'un texte coupé.
const CHAR_PX = 6.6;

/** Lignes du tableau Ventilation : une par pièce contrôlée, avec ses écarts. */
export function airRows(check, names) {
  return (check?.rooms ?? []).map((r) => {
    // Une pièce peut manquer à deux règles : chacune est citée.
    const gaps = (check.findings ?? []).filter((f) => f.room_id === r.room_id);
    return {
      key: r.room_id,
      id: r.room_id,
      pick: r.room_id,
      room: names[r.room_id] ?? "",
      required: r.required_m3h ?? null,
      provided: r.provided_m3h ?? null,
      gaps,
      ok: r.ok,
      rule_ids: [...new Set([...gaps.map((f) => f.rule_id), r.rule_id])],
    };
  });
}
