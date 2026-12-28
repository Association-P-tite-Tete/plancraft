// Dialogue Exporter et imprimer (S24.16) : logique sans affichage, partagée par le bureau et le
// navigateur. Formats et options viennent du cœur (`ui_export_dialog`), générés depuis le
// registre ; ce module prépare seulement la demande d'export.

/** Valeurs de départ des options d'un format : celles proposées par le cœur (REQ-11). */
export function initialValues(format) {
  const values = {};
  for (const o of format?.options ?? []) values[o.name] = o.value ?? null;
  return values;
}

/** Valeur saisie convertie selon la nature de l'option ; vide → `null` (défaut du schéma). */
export function convert(option, raw) {
  if (raw === "" || raw === null || raw === undefined) return null;
  if (option.kind === "boolean") return Boolean(raw);
  if (option.kind === "number" || option.kind === "integer") {
    const n = Number(String(raw).replace(",", "."));
    if (!Number.isFinite(n)) return null;
    return option.kind === "integer" ? Math.round(n) : n;
  }
  if (option.kind === "choice") {
    const c = option.choices.find((c) => String(c.value) === String(raw));
    return c ? c.value : null;
  }
  return raw;
}

/** Demande d'export : format, options non vides, feuilles cochées (REQ-03). */
export function buildRequest(format, values, checked) {
  const options = {};
  for (const o of format.options) {
    const v = values[o.name];
    if (v !== null && v !== undefined && v !== "") options[o.name] = v;
  }
  const request = { format: format.id, options };
  if (format.sheets) request.sheet_ids = [...checked];
  return request;
}

/** Format du dialogue ou document d'un panneau (rapport de visite, S24.19) et nom de fichier sans
 *  extension : celui du projet, suivi du nom du document pour ne pas écraser le dossier de plans, ou
 *  de celui du dossier que le format écrit (S14.17). */
export function exportTarget(dialog, id) {
  const format = dialog.formats.find((f) => f.id === id);
  if (format) return { format, stem: format.folder ? `${dialog.file_stem} - ${format.folder.suffix}` : dialog.file_stem };
  const document = dialog.documents?.find((f) => f.id === id);
  return { format: document, stem: document ? `${dialog.file_stem} - ${document.name}` : dialog.file_stem };
}

/** Nom de fichier proposé : nom du projet et extension du fichier écrit (REQ-04) : celle que
 *  nomme l'option `format` si la commande en écrit plusieurs (STL, 3MF), sinon la première. */
export function fileName(stem, format, options = {}) {
  const chosen = `.${options.format}`;
  const extension = format?.extensions?.find((e) => e === chosen) ?? format?.extensions?.[0] ?? "";
  const safe = String(stem ?? "").replace(/[\\/:*?"<>|]+/g, "-").trim() || "PlanCraft";
  return `${safe}${extension}`;
}

/** L'export peut partir : un format, ses options obligatoires remplies, et au moins une feuille
 *  s'il n'écrit qu'elles (la page à partager a déjà ses plans). */
export function ready(format, checked, sheets, values = {}) {
  if (!format) return false;
  const empty = (o) => values[o.name] === null || values[o.name] === undefined || values[o.name] === "";
  if (format.options?.some((o) => o.required && empty(o))) return false;
  if (format.sheets && !format.folder && sheets.length > 0) return checked.length > 0;
  return true;
}
