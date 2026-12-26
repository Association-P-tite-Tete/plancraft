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

/** Nom des pièces par identifiant, d'après `room.list`. */
export function roomNames(list) {
  return Object.fromEntries((list?.rooms ?? []).map((r) => [r.room_id, r.name]));
}

/**
 * Lignes du tableau Thermique : une par paroi, plancher ou menuiserie du rapport. `state` :
 * `gap` (écart à la règle), `missing` (λ, R ou Uw à saisir), `review` (laissé à l'examen) ou `none`.
 */
export function thermalRows(report, check, names) {
  const gaps = new Map();
  for (const f of check?.findings ?? []) {
    gaps.set(f.object_id, [...(gaps.get(f.object_id) ?? []), f]);
  }
  const review = new Set((check?.not_checked ?? []).map((n) => n.object_id));
  // Une fenêtre de toit se choisit avec sa toiture : `pick` donne l'objet à sélectionner.
  const row = (id, label, x, u, pick = id) => {
    const found = gaps.get(id) ?? [];
    return {
      id,
      pick,
      label,
      level_id: x.level_id,
      room: names[x.room_id] ?? "",
      boundary: x.boundary ?? null,
      area_mm2: x.area_mm2,
      u: u ?? null,
      gaps: found,
      rule_id: found[0]?.rule_id ?? null,
      state: found.length ? "gap" : x.thermal_data_missing ? "missing" : review.has(id) ? "review" : "none",
    };
  };
  return [
    ...(report?.walls ?? []).map((w) => row(w.wall_id, "energy-row-wall", w, w.u_w_m2k)),
    ...(report?.floors ?? []).map((f) =>
      row(f.slab_id ?? f.roof_id ?? f.room_id, `energy-row-${dashed(f.kind)}`, f, f.u_w_m2k),
    ),
    ...(report?.windows ?? []).map((o) => o.roof_id
        ? row(o.opening_id, "energy-row-roof-window", o, o.uw, o.roof_id)
        : row(o.opening_id, `opening-kind-${dashed(o.kind)}`, o, o.uw),
    ),
  ];
}

// Déjà lus sur leur ligne : donnée manquante, règle non vérifiée.
const ON_ROW = ["thermal_data_missing", "rule_unverified"];

/** Avertissements généraux des rapports donnés, une seule fois chacun, avec une clé stable. */
export function reportNotes(...reports) {
  const notes = new Map();
  for (const w of reports.flatMap((r) => r?.warnings ?? [])) {
    if (!ON_ROW.includes(w.code)) notes.set(`${w.code}|${JSON.stringify(w.params ?? {})}`, w);
  }
  return [...notes].map(([key, w]) => ({ ...w, key }));
}

/** Lignes du tableau Ventilation : une par pièce contrôlée, avec ses écarts. */
export function airRows(check, names) {
  return (check?.rooms ?? []).map((r) => {
    const gaps = (check.findings ?? []).filter((f) => f.room_id === r.room_id);
    return {
      id: r.room_id,
      pick: r.room_id,
      room: names[r.room_id] ?? "",
      required: r.required_m3h ?? null,
      provided: r.provided_m3h ?? null,
      gaps,
      ok: r.ok,
      rule_id: r.rule_id,
    };
  });
}
