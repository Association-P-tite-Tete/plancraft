// Panneau Pièces, surfaces et lots (S24.7) : mise en forme seule. Les surfaces, les totaux et
// les avertissements viennent de `surface.report` et `lot.report` (INV-7) : rien n'est
// additionné ni recalculé ici.

/** Vue plan de l'application, cadrée sur la pièce choisie (REQ-03). */
export const PLAN_VIEW = "plan";

/** Surface en m², deux décimales, séparateur de la langue (INV-8) ; tiret si absente. */
export function m2(mm2, lang = "fr") {
  if (mm2 === undefined || mm2 === null) return "–";
  const n = new Intl.NumberFormat(lang, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  return `${n.format(mm2 / 1e6)} m²`;
}

/** Clé de traduction d'un code (`shower_room` → `room-usage-shower-room`). */
export function codeKey(prefix, code) {
  return `${prefix}-${String(code).replaceAll("_", "-")}`;
}

/** Valeurs d'une liste fermée lues dans le schéma d'entrée d'une commande (`command.describe`). */
export function enumOf(describe, def) {
  return describe?.input_schema?.$defs?.[def]?.enum ?? [];
}

/**
 * Groupes par niveau pour la liste : pièces de `surface.report` complétées de leur usage
 * (`room.list`), avertissements rattachés à leur pièce, totaux du rapport tels quels.
 */
export function groups(report, rooms = []) {
  const usage = new Map(rooms.map((r) => [r.room_id, r.usage ?? null]));
  const byRoom = new Map();
  for (const w of report?.warnings ?? []) {
    if (!w.room_id) continue;
    if (!byRoom.has(w.room_id)) byRoom.set(w.room_id, []);
    byRoom.get(w.room_id).push(w);
  }
  return (report?.levels ?? []).map((l) => ({
    level_id: l.level_id,
    name: l.name,
    totals: l.totals,
    rooms: l.rooms.map((r) => ({
      ...r,
      usage: usage.get(r.room_id) ?? null,
      warnings: byRoom.get(r.room_id) ?? [],
    })),
  }));
}

/** Avertissements du rapport qui ne visent aucune pièce (règle non vérifiée, pays sans règle). */
export function projectWarnings(report) {
  return (report?.warnings ?? []).filter((w) => !w.room_id);
}

/** La surface habitable dépend d'une règle au statut `unverified` (REQ-11). */
export function unverified(report) {
  return Boolean(report?.rule && report.rule.verified === false);
}

/** Texte traduit d'un avertissement `{code, rule_id?, room_id?}` (REQ-05). */
export function warningText(t, w) {
  return t(codeKey("warning", w.code), { rule_id: w.rule_id ?? "" });
}

/**
 * Crée un lot avec les pièces choisies en une seule opération annulable (REQ-08) : groupe
 * d'historique autour de `lot.create` puis `lot.assign_rooms` (avec l'identifiant rendu par
 * la création). Un échec annule le groupe entier : rien ne reste à moitié fait.
 */
export async function createLot(call, { number, name, kind, roomIds }) {
  const input = { number, kind };
  if (name) input.name = name;
  await call("history.begin_group", { label: "lot.create" });
  let lotId = null;
  try {
    lotId = (await call("lot.create", input)).lot_id;
    await call("lot.assign_rooms", { lot_id: lotId, room_ids: roomIds });
  } catch (e) {
    await call("history.end_group", {});
    if (lotId) await call("history.undo", {});
    throw e;
  }
  await call("history.end_group", {});
  return lotId;
}

/** Phase de `surface.report` → état demandé à `room.list` : ces commandes n'ont pas la même liste. */
const ROOM_PHASE = { existing: "existing", projected: "project" };

/** Phase de `room.list` qui montre les mêmes pièces que `surface.report` pour `phase`. */
export function roomPhase(phase) {
  return ROOM_PHASE[phase];
}

/** Formats de `shares.export`. */
export const SHARES_FORMATS = ["xlsx", "ods", "csv"];

/**
 * Coefficient saisi, virgule ou point : nombre, `null` si le champ est vide (retour à la valeur
 * fournie), `undefined` si la saisie n'est pas un nombre.
 */
export function coefficient(text) {
  const s = String(text).trim().replace(",", ".");
  if (s === "") return null;
  const n = Number(s);
  return Number.isFinite(n) ? n : undefined;
}

/** Avertissements de `shares.compute` traduits : pièce non comptée, surfaces pondérées nulles. */
export function sharesWarnings(t, report) {
  const keys = { room_not_closed: "panel-shares-not-closed", no_weighted_area: "panel-shares-no-weight" };
  return (report?.warnings ?? []).map((w) => ({
    code: w.code,
    room_id: w.room_id ?? "",
    text: t(keys[w.code] ?? codeKey("warning", w.code), { number: w.number ?? "", name: w.name ?? "" }),
  }));
}

/** Usages présents dans les lots de `shares.compute`, avec le coefficient appliqué. */
export function sharesUsages(report) {
  const seen = new Map();
  for (const r of (report?.lots ?? []).flatMap((l) => l.rooms)) {
    if (r.usage && !seen.has(r.usage)) seen.set(r.usage, r.coefficient);
  }
  return [...seen].map(([usage, coefficient]) => ({ usage, coefficient }));
}
