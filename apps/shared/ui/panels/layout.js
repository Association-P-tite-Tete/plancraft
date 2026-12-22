// Opérations pures sur la disposition des panneaux (S24.2) : `{slots, active, sizes}`, telle
// que `ui.layout.get` la rend et que `ui.layout.set` l'enregistre.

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

/** Active l'onglet `id` de l'emplacement `slot`. */
export function activate(layout, slot, id) {
  const l = copy(layout);
  l.active[slot] = id;
  return l;
}
