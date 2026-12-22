// Panneau Dossier acquéreur (S11.4) : fonctions pures, testées sans interface.

/** Sections du dossier, dans l'ordre du PDF. */
export const SECTIONS = ["cover", "plans", "surfaces", "description", "renders", "diagnostics"];

/** Clés de traduction des sections (écrites en entier pour le contrôle i18n). */
export const SECTION_KEYS = {
  cover: "dossier-section-cover",
  plans: "dossier-section-plans",
  surfaces: "dossier-section-surfaces",
  description: "dossier-section-description",
  renders: "dossier-section-renders",
  diagnostics: "dossier-section-diagnostics",
};

/** Clés de traduction des avertissements ; code inconnu : le code lui-même. */
export const WARNING_KEYS = {
  rule_unverified: "panel-dossier-warning-rule-unverified",
  ai_generated_render: "panel-dossier-warning-ai-render",
  diagnostic_expired: "panel-dossier-warning-diagnostic-expired",
};

/** Chemins des visuels saisis un par ligne, sans lignes vides. */
export function renderPaths(text) {
  return (text ?? "")
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter(Boolean);
}

/** Libellé d'un lot : numéro et nom. */
export function lotLabel(lot) {
  return lot.name ? `${lot.number} ${lot.name}` : lot.number;
}

/**
 * Entrée de `dossier.generate` : `lot_ids` seulement si une partie des lots est choisie,
 * `renders` seulement s'il y en a.
 */
export function generateArgs(path, lots, chosen, rendersText) {
  const args = { path: path.trim() };
  const renders = renderPaths(rendersText);
  if (renders.length) args.renders = renders;
  const ids = lots.map((l) => l.lot_id).filter((id) => chosen.has(id));
  if (lots.length && ids.length < lots.length) args.lot_ids = ids;
  return args;
}

/** Chemin de sortie acceptable : un fichier `.pdf`. */
export function validPath(path) {
  return /\.pdf$/i.test((path ?? "").trim());
}
