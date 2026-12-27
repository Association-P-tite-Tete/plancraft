// Opérations pures sur la disposition des panneaux (S24.2) : `{slots, active, sizes}`, telle
// que `ui.layout.get` la rend et que `ui.layout.set` l'enregistre.
import { drawn } from "../roof/roof.js";

const copy = (layout) => ({
  slots: Object.fromEntries(Object.entries(layout?.slots ?? {}).map(([s, ids]) => [s, [...ids]])),
  active: { ...(layout?.active ?? {}) },
  sizes: { ...(layout?.sizes ?? {}) },
});

/** Panneaux déclarés de l'emplacement `slot`, dans l'ordre de la disposition. */
export function panelsOf(slot, panels, layout) {
  const byId = new Map((panels ?? []).map((p) => [p.id, p]));
  return (layout?.slots?.[slot] ?? []).map((id) => byId.get(id)).filter(Boolean);
}

/** Ferme le panneau `id`. */
export function close(layout, id) {
  const l = copy(layout);
  for (const [s, ids] of Object.entries(l.slots)) {
    l.slots[s] = ids.filter((x) => x !== id);
    if (l.active[s] === id) {
      if (l.slots[s].length) l.active[s] = l.slots[s][0];
      else delete l.active[s];
    }
  }
  return l;
}

/** Ouvre le panneau `id` (ou le déplace) dans l'emplacement `slot` et l'active. */
export function open(layout, id, slot) {
  const l = close(layout, id);
  l.slots[slot] = [...(l.slots[slot] ?? []), id];
  l.active[slot] = id;
  return l;
}

/**
 * Onglets qui cèdent la place à l'inspecteur quand on choisit un objet dans la vue. Les autres
 * (Objets, Pièces, Contrôles, Métrés…) choisissent eux-mêmes des objets et gardent la leur.
 */
const YIELDS = ["library", "journal"];

/**
 * Vrai si l'inspecteur doit passer devant : l'outil Sélection vient de choisir un autre objet
 * (`before` et `now` : états successifs de l'application), sans rien créer ni modifier. Un objet
 * ajouté à la sélection (Maj+clic) laisse l'onglet en place : on réunit des objets pour un bloc.
 */
export function showsInspector(before, now, active, shown) {
  // Outil réglé par petits dessins (S15.10/REQ-02) : ils sont dans l'inspecteur.
  const command = now?.status?.command_bar?.command;
  if (drawn(now?.status?.command_bar) && before?.status?.command_bar?.command !== command) {
    return active !== "inspector" && shown.some((p) => p.id === "inspector");
  }
  return (
    YIELDS.includes(active) &&
    shown.some((p) => p.id === "inspector") &&
    now?.status?.tool === "select" &&
    before?.status?.doc === now.status.doc &&
    before.status.history_len === now.status.history_len &&
    before.status.history_applied === now.status.history_applied &&
    now.selection_count > 0 &&
    !(before.selection_count > 0 && now.selection_count > before.selection_count) &&
    (before.selection_count !== now.selection_count ||
      before.inspector?.object_id !== now.inspector?.object_id)
  );
}

/** Active l'onglet `id` de l'emplacement `slot`. */
export function activate(layout, slot, id) {
  const l = copy(layout);
  l.active[slot] = id;
  return l;
}
