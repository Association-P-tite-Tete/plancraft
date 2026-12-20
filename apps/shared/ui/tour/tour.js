// Visite guidée (S25.6) : logique sans interface, testée seule.
// Les étapes viennent de `data/ui/tour.json` (via `tour.status`) ; chacune vise une zone de
// l'interface marquée `data-tour="<id>"`.

/** Identifiant de zone d'une cible `area:<id>`, `panel:<id>` ou `tool:<id>`. */
export function targetId(target) {
  const i = target.indexOf(":");
  return i < 0 ? target : target.slice(i + 1);
}

/** Élément de la page visé par une étape, ou `null` s'il n'est pas affiché. */
export function findTarget(step, root = globalThis.document) {
  if (!root) return null;
  const el = root.querySelector(`[data-tour="${targetId(step.target)}"]`);
  if (!el) return null;
  // Masqué (mode simple, panneau fermé) : `hidden` ou sans boîte.
  if (el.closest("[hidden]")) return null;
  return el;
}

/**
 * Première étape affichable à partir de `from` dans le sens `dir` (+1 ou -1) : une étape dont
 * l'élément est absent est sautée (REQ-10). Rend -1 s'il n'y en a plus.
 */
export function nextVisible(steps, from, dir, find) {
  for (let i = from; i >= 0 && i < steps.length; i += dir) {
    if (find(steps[i])) return i;
  }
  return -1;
}

/** Faut-il proposer la visite et l'exemple au démarrage (REQ-05, REQ-08) ? */
export function shouldOffer(status) {
  return !!status && status.state === "new";
}
