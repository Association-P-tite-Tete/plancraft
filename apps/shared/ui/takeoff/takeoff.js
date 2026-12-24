// Panneau Métrés et estimation (S24.12) : mise en forme seule. Quantités, prix, marges, TVA et
// totaux viennent de `takeoff.compute` et `estimate.build` ; montants en centimes entiers
// jusqu'à l'affichage.

/** Vue plan de l'application, cadrée sur les objets d'une ligne (REQ-12). */
export const PLAN_VIEW = "plan";

/** Regroupements proposés (REQ-01, REQ-02). */
export const GROUPINGS = ["lot", "room", "phase"];

/** Formats d'export (REQ-11). */
export const FORMATS = ["xlsx", "ods", "csv"];

/** Clé de traduction d'un code (`floor_covering` → `takeoff-category-floor-covering`). */
export function codeKey(prefix, code) {
  return `${prefix}-${String(code).replaceAll("_", "-")}`;
}

/** Montant en euros selon la langue, depuis des centimes. */
export function money(cents, lang = "fr") {
  if (cents === undefined || cents === null) return "–";
  return new Intl.NumberFormat(lang, { style: "currency", currency: "EUR" }).format(cents / 100);
}

/** Quantité avec son unité (`m2` affiché `m²`), décimales selon l'unité. */
export function quantity(q, unit, lang = "fr") {
  const digits = unit === "u" ? 0 : unit === "m3" ? 3 : 2;
  const n = new Intl.NumberFormat(lang, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  const shown = { m2: "m²", m3: "m³", ml: "ml", u: "u" }[unit] ?? unit;
  return `${n.format(q)} ${shown}`;
}

/** Désignation d'une ligne ou d'un total : nom de forme, sinon catégorie traduite. */
export function designation(t, row) {
  if (row.price_label) return row.price_label;
  if (row.label) return row.label;
  const cat = t(codeKey("takeoff-category", row.category));
  return row.kind ? `${cat} · ${row.kind}` : cat;
}

/** Nom d'un groupe de totaux `{room_id?, lot_id?, phase?}`. */
export function groupName(t, group, names = {}) {
  if (group.room_id) return names.rooms?.[group.room_id] ?? group.room_id;
  if (group.lot_id) return names.lots?.[group.lot_id] ?? group.lot_id;
  if (group.phase) return t(`legend-phase-${group.phase}`);
  return t("panel-takeoff-ungrouped");
}

/** Totaux de `takeoff.compute` rangés par groupe, dans l'ordre du rapport. */
export function byGroup(totals = []) {
  const out = new Map();
  for (const row of totals) {
    const key = JSON.stringify(row.group ?? {});
    if (!out.has(key)) out.set(key, { group: row.group ?? {}, rows: [] });
    out.get(key).rows.push(row);
  }
  return [...out.values()];
}

/** Codes dont le prix vient encore de la bibliothèque : ce que copiera « Figer les prix ». */
export function toFreeze(estimate) {
  return [...new Set((estimate?.lines ?? []).filter((l) => l.price_source === "user").map((l) => l.code))];
}

/**
 * Prix figé d'une ligne (REQ-09) : date de copie et écart en centimes avec la bibliothèque de
 * l'utilisateur (positif : la bibliothèque est plus chère aujourd'hui).
 */
export function frozenInfo(line, projectPrices = [], userPrices = []) {
  if (line.price_source !== "project" || !line.code) return null;
  const p = projectPrices.find((x) => x.code === line.code);
  if (!p) return null;
  const u = userPrices.find((x) => x.code === line.code);
  return { copied_on: p.copied_on ?? null, delta_cents: u ? u.unit_price_cents - p.unit_price_cents : null };
}

/** Prix saisi en euros (`42,50`) vers des centimes entiers, ou `null`. */
export function cents(text) {
  const s = String(text ?? "").trim().replace(/\s/g, "").replace(",", ".");
  if (!/^\d+(\.\d{1,2})?$/.test(s)) return null;
  const [e, c = ""] = s.split(".");
  return Number(e) * 100 + Number(c.padEnd(2, "0"));
}

/**
 * Entrée de `pricebook.set` pour donner un prix utilisateur à une ligne sans prix (REQ-06) :
 * code tiré de la catégorie (et du matériau), lié à cette catégorie pour que l'estimation le
 * retrouve.
 */
export function priceInput(t, line, unitPriceCents, vatRate) {
  const code = [line.category, line.material_id, line.kind].filter(Boolean).join("-").toUpperCase();
  const input = {
    scope: "user",
    code,
    label: designation(t, { ...line, price_label: null }),
    unit: line.unit,
    unit_price_cents: unitPriceCents,
    vat_rate: vatRate,
    category: line.category,
  };
  if (line.material_id) input.material_id = line.material_id;
  if (line.kind) input.kind = line.kind;
  return input;
}
