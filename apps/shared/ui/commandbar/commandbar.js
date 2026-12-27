// Barre de commande (S14.10) : aides pures, testées sans interface.

/** Texte sans accents ni majuscules, pour comparer une saisie à un libellé. */
export function fold(s) {
  return String(s ?? "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

/**
 * Commandes proposées pour la saisie `query` (REQ-06) : outils dont le nom traduit, un mot de ce
 * nom, le nom de la commande ou une de ses parties commence par la saisie. Les outils viennent de
 * la palette (`status.palette`), déjà filtrée par le mode.
 */
export function search(trades, t, query, limit = 8) {
  const q = fold(query).trim();
  if (!q) return [];
  const out = [];
  for (const trade of trades ?? []) {
    for (const tool of trade.tools) {
      const label = t(`tool-${tool.id}`);
      const words = [label, ...label.split(/[\s'’-]+/), tool.command, ...tool.command.split(/[._]/)];
      if (words.some((w) => fold(w).startsWith(q))) {
        out.push({ tool: tool.id, command: tool.command, label, icon: tool.icon, available: tool.available });
      }
    }
  }
  return out.slice(0, limit);
}

/** Valeur montrée dans une pastille : longueur dans l'unité du projet, sinon la valeur. */
export function shownValue(bar, field) {
  if (bar.display?.[field.name] !== undefined) return bar.display[field.name];
  const v = field.value;
  if (v === null || v === undefined) return "";
  if (typeof v === "number") return String(Math.round(v * 100) / 100);
  return String(v);
}

/** Réglages montrés en premier : ceux qu'on change à chaque tracé. */
const FIRST = ["thickness", "thickness_mm", "width", "width_mm", "height", "height_mm"];

/** Réglage qui dit ce que l'outil pose, par commande : montré avant les dimensions. */
const WHAT = {
  "kitchen.cabinet.place": "kind",
  "kitchen.cutout.add": "kind",
  "kitchen.appliance.place": "kind",
  "schedule.create": "category",
  "sheet.create": "name",
};

/**
 * Champs dans l'ordre d'affichage : ce que l'outil pose, dimensions courantes, autres longueurs, puis le reste dans
 * l'ordre du schéma. La bande est étroite : l'essentiel reste visible sans la faire défiler.
 */
export function ordered(bar) {
  const rank = (f) => {
    if (f.name === WHAT[bar.command]) return -1;
    const i = FIRST.indexOf(f.name);
    if (i >= 0) return i;
    return FIRST.length + (bar.lengths?.includes(f.name) ? 0 : 1);
  };
  return [...(bar?.fields ?? [])].sort((a, b) => rank(a) - rank(b));
}
