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
