// Rail des métiers et palettes (S14.9) : aides pures, testées sans interface.

/** Clé de traduction du nom d'un métier (`kitchen_bath` → `trade-kitchen-bath`). */
export function tradeKey(id) {
  return `trade-${id.replaceAll("_", "-")}`;
}

/** Variable CSS de la couleur d'un métier (jetons `trade.*`). */
export function tradeColor(id) {
  return `var(--trade-${id.replaceAll("_", "-")})`;
}

/** Métier qui porte l'outil `tool`, ou `undefined`. */
export function tradeOf(trades, tool) {
  return trades.find((t) => t.tools.some((x) => x.id === tool))?.id;
}

/** Métier montré : le choix de l'utilisateur s'il existe encore, sinon celui de l'outil actif,
 * sinon le premier. */
export function currentTrade(trades, chosen, tool) {
  if (chosen && trades.some((t) => t.id === chosen)) return chosen;
  return tradeOf(trades, tool) ?? trades[0]?.id;
}
