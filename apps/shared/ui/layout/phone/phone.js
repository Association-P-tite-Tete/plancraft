// Forme téléphone (S14.18) : volets du bas et destinations, sans interface.

/** Destinations de la barre du bas (REQ-02), dans l'ordre : volet ouvert, `null` pour le plan. */
export const PLACES = [
  { id: "plan", icon: "plan", sheet: null },
  { id: "survey", icon: "measure", sheet: "survey" },
  { id: "sheets", icon: "sheet", sheet: "sheets" },
  { id: "journal", icon: "history", sheet: "journal" },
];

/** Volets qui montrent un seul panneau : `ui.panels`, sans ses onglets. */
export const SINGLE = { sheets: "sheets", journal: "journal" };

/** Volets de la barre d'actions, avec la clé de leur titre. */
const TITLES = { tools: "nav-tools", panels: "menu-view-panels", menu: "nav-menu" };

/** Clé du titre du volet `sheet`. */
export function titleKey(sheet) {
  return TITLES[sheet] ?? `nav-${sheet}`;
}

/** Destination allumée quand le volet `sheet` est ouvert. */
export function placeOf(sheet) {
  return PLACES.find((p) => p.sheet && p.sheet === sheet)?.id ?? "plan";
}

/** Outils du relevé sur place : dessiner, mesurer, noter un défaut. */
const SURVEY = ["sketch", "measure", "wall", "partition", "door", "window", "dimension", "defect-add"];

/** Outils du relevé que montre la palette, dans cet ordre. */
export function surveyTools(trades) {
  const all = trades.flatMap((t) => t.tools);
  return SURVEY.map((id) => all.find((x) => x.id === id)).filter(Boolean);
}

/** Écran trop étroit pour les trois colonnes, sans être un téléphone (fenêtre réduite), en pixels. */
export const NARROW = 700;

/** Disposition pour la forme `form` donnée par le cœur et une page large de `width` pixels. */
export function layoutOf(form, width) {
  return form === "desktop" && width < NARROW ? "phone" : form;
}
