// Panneau Dossiers (S11.4, S11.10) : fonctions pures, testées sans interface.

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
  welcome: "dossier-section-welcome",
  outside: "dossier-section-outside",
  rooms: "dossier-section-rooms",
  open_house: "dossier-section-open-house",
  site: "dossier-section-site",
  notice: "dossier-section-notice",
  energy: "dossier-section-energy",
  contact: "dossier-section-contact",
};

/** Rubriques de la brochure de visite, dans l'ordre du PDF. */
export const VISIT_SECTIONS = [
  "cover",
  "welcome",
  "outside",
  "rooms",
  "plans",
  "open_house",
  "site",
  "notice",
  "energy",
  "contact",
];

/** Clés de traduction des avertissements ; code inconnu : le code lui-même. */
export const WARNING_KEYS = {
  rule_unverified: "panel-dossier-warning-rule-unverified",
  ai_generated_render: "panel-dossier-warning-ai-render",
  diagnostic_expired: "panel-dossier-warning-diagnostic-expired",
  realistic_model_missing: "panel-dossier-warning-model-missing",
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

// --- Brochure de visite (S11.10) ---------------------------------------------------------------

/** Vue 3D affichée dans l'application. */
const CURRENT_VIEW = "3d";

/** Réglages de départ de la brochure. */
export function defaults() {
  return {
    length: "full",
    hidden: [],
    images: {},
    texts: {},
    energy: "",
    equipment: "",
    contact: { name: "", phone: "", email: "" },
    address: false,
  };
}

/** Réglages gardés, complétés par ceux de départ. */
export function restore(kept) {
  const d = defaults();
  if (!kept || typeof kept !== "object") return d;
  return { ...d, ...kept, contact: { ...d.contact, ...(kept.contact ?? {}) } };
}

/** Entrée commune de `dossier.preview` et `dossier.generate` : seulement ce qui est choisi. */
export function visitArgs(v) {
  const args = { template_id: "visit", length: v.length };
  if (v.hidden.length) args.sections = VISIT_SECTIONS.filter((s) => !v.hidden.includes(s));
  if (Object.keys(v.images).length) args.images = v.images;
  if (Object.keys(v.texts).length) args.texts = v.texts;
  if (v.energy) args.energy_target = v.energy;
  if (v.equipment) args.equipment = v.equipment;
  const contact = Object.fromEntries(
    Object.entries(v.contact)
      .map(([k, s]) => [k, (s ?? "").trim()])
      .filter(([, s]) => s),
  );
  if (Object.keys(contact).length) args.contact = contact;
  if (v.address) args.show_address = true;
  return args;
}

/** Choix affiché pour une image : cadrage automatique, vue 3D affichée, ou fichier. */
export function imageMode(choice) {
  if (choice?.path) return "file";
  return choice?.view_id ? "view" : "auto";
}

export function imageChoice(mode) {
  return mode === "view" ? { view_id: CURRENT_VIEW } : null;
}

/** Nom de fichier proposé, sans caractère refusé par un système. */
export function fileStem(project) {
  const s = (project ?? "").replace(/[\\/:*?"<>|]/g, "-").trim();
  return s ? `${s} - brochure` : "brochure";
}
