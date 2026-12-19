// Panneau Feuilles (S24.11) : fonctions pures, testées sans interface.

/** Échelles normalisées proposées pour une fenêtre de vue (REQ-05). */
export const SCALES = [1, 5, 10, 20, 50, 100, 200, 500];

/** Format de feuille depuis le papier du profil du projet (`a3` → `A3`) ; A3 sinon. */
export function paperFormat(paper) {
  const p = String(paper ?? "").toUpperCase();
  return ["A4", "A3", "A2", "A1", "A0"].includes(p) ? p : "A3";
}

/** Feuille d'identifiant `id` dans la liste de `sheet.list`. */
export function sheetOf(sheets, id) {
  return id ? (sheets ?? []).find((s) => s.sheet_id === id) ?? null : null;
}

/** Fenêtre de vue sélectionnée dans l'éditeur, s'il y en a une. */
export function selectedViewport(sheet, selected) {
  if (!sheet || selected?.kind !== "viewport") return null;
  return sheet.viewports.find((v) => v.viewport_id === selected.id) ?? null;
}

/** Nom d'une nouvelle feuille : « Feuille 3 » après deux feuilles. */
export function nextName(base, sheets) {
  return `${base} ${(sheets?.length ?? 0) + 1}`;
}
