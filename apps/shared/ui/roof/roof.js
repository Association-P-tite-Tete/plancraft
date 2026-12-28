// Types de lucarnes et de fenêtres de toit (S15.10) : la liste vient de `roof_opening.types`,
// jamais d'ici ; ce module dit seulement à quel réglage de la commande va chaque dessin.

/** Commandes dont des réglages se choisissent par dessins. */
export const COMMANDS = ["dormer.create", "dormer.update", "roof_window.place", "roof_window.update"];

const item = (field) => (x) => ({ value: x[field], name_key: x.name_key, action_key: x.action_key, icon: x.icon, size: { width_mm: x.width_mm, height_mm: x.height_mm } });

/** Grilles de dessins de `command` : `[{ field, legend, items }]`. */
export function groups(command, types) {
  if (!types || !COMMANDS.includes(command)) return [];
  if (command.startsWith("dormer.")) {
    return [
      { field: "kind", legend: "roof-type-shape", items: types.dormers.map(item("kind")) },
      { field: "placement", legend: "roof-type-placement", items: types.placements.map(item("placement")) },
    ];
  }
  return [{ field: "operation", legend: "roof-type-operation", items: types.windows.map(item("operation")) }];
}

/** L'outil actif de la barre `bar` se règle-t-il par dessins ? */
export const drawn = (bar) => COMMANDS.includes(bar?.command);

/** Champs que les dessins de `command` règlent déjà : l'inspecteur ne les répète pas. */
export const pictured = (command) =>
  !COMMANDS.includes(command) ? [] : command.startsWith("dormer.") ? ["kind", "placement"] : ["operation"];

/** Valeurs des réglages de la barre de commande ou du formulaire de l'objet choisi. */
export const barValues = (bar) => Object.fromEntries((bar?.fields ?? []).map((f) => [f.name, f.value]));

const placed = (command) => command.endsWith(".update");

/**
 * Dessins à cocher de `group`, et ceux qui sont une action sur un objet posé : amener une lucarne à
 * l'aplomb du mur se fait une fois, rien ne dit ensuite qu'elle y est.
 */
export const states = (command, group) => group.items.filter((x) => !placed(command) || !x.action_key);
export const actions = (command, group) => group.items.filter((x) => placed(command) && x.action_key);

/**
 * Réglages à envoyer quand `value` est choisi pour un objet de réglages `values` : le type, puis,
 * pour un objet encore à poser, ses dimensions de départ là où celles de l'ancien type n'ont pas
 * été changées, et la pente d'office. Un objet posé garde ses dimensions, et sa commande décide de
 * sa pente.
 */
export function changes(command, group, value, values = {}) {
  const size = (v) => group.items.find((x) => x.value === v)?.size ?? {};
  const was = size(current(group, values));
  const typed = (k) => values[k] !== undefined && values[k] !== null && values[k] !== was[k];
  // Hauteur laissée vide : la commande la règle elle-même.
  const blank = (k) => values[k] === undefined || values[k] === null;
  const own = Object.entries(size(value)).filter(([k, v]) => v !== undefined && !typed(k) && !(k === "height_mm" && blank(k)));
  const slope = group.field === "kind" && typeof values.slope_deg === "number" && value !== values.kind;
  return [[group.field, value], ...(placed(command) ? [] : own), ...(slope && !placed(command) ? [["slope_deg", null]] : [])];
}

/** Réglage absent : le premier de la liste pour une position (« sur le toit »), sinon aucun. */
export function current(group, values) {
  const v = values?.[group.field];
  if (v !== undefined && v !== null) return v;
  return group.field === "placement" ? group.items[0]?.value : undefined;
}
