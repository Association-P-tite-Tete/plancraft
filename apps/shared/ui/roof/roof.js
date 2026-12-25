// Types de lucarnes et de fenêtres de toit (S15.10) : la liste vient de `roof_opening.types`,
// jamais d'ici ; ce module dit seulement à quel réglage de la commande va chaque dessin.

/** Commandes dont des réglages se choisissent par dessins. */
export const COMMANDS = ["dormer.create", "dormer.update", "roof_window.place", "roof_window.update"];

const item = (field) => (x) => ({ value: x[field], name_key: x.name_key, icon: x.icon, size: { width_mm: x.width_mm, height_mm: x.height_mm } });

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

/**
 * Réglages à envoyer quand `value` est choisi : le type, puis ses dimensions de départ pour un
 * objet encore à poser (un objet posé garde les siennes).
 */
export function changes(command, group, value) {
  const size = group.items.find((x) => x.value === value)?.size ?? {};
  const own = command.endsWith(".update") ? [] : Object.entries(size).filter(([, v]) => v !== undefined);
  return [[group.field, value], ...own];
}

/** Réglage absent : le premier de la liste pour une position (« sur le toit »), sinon aucun. */
export function current(group, values) {
  const v = values?.[group.field];
  if (v !== undefined && v !== null) return v;
  return group.field === "placement" ? group.items[0]?.value : undefined;
}
