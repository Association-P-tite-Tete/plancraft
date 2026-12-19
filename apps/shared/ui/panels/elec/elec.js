// Panneau Tableau (S24.8) : mise en forme des sorties `elec.*`, sans logique métier (INV-1) :
// sections, calibres et contrôles viennent des commandes (INV-7).

/** Usages proposés pour un nouveau circuit, dans l'ordre du menu (enum `CircuitUsage`). */
export const USAGES = [
  "lighting",
  "sockets",
  "worktop_sockets",
  "cooking",
  "oven",
  "washing_machine",
  "dishwasher",
  "dryer",
  "freezer",
  "water_heater",
  "heating",
  "ev_charging",
  "shutters",
  "ventilation",
  "other",
];

/**
 * Arbre d'un tableau : différentiels puis leurs circuits ; les circuits sans différentiel en
 * dernier groupe (`rcd: null`).
 * @param {{ id: string, equipment?: { id: string, kind: string }[] }} panel sortie de `elec.panel.list`
 * @param {{ circuit_id: string, panel_id: string, rcd_id?: string, number: number }[]} circuits sortie de `elec.circuit.list`
 */
export function tree(panel, circuits) {
  const mine = circuits.filter((c) => c.panel_id === panel.id).sort((a, b) => a.number - b.number);
  const rcds = (panel.equipment ?? []).filter((e) => e.kind === "rcd");
  const groups = rcds.map((r) => ({ rcd: r, circuits: mine.filter((c) => c.rcd_id === r.id) }));
  const loose = mine.filter((c) => !rcds.some((r) => r.id === c.rcd_id));
  if (loose.length) groups.push({ rcd: null, circuits: loose });
  return groups;
}

/** Appareils de la sélection qui sont des appareils électriques (sortie de `elec.list`). */
export function selectedDevices(selection, devices) {
  const known = new Set((devices ?? []).map((d) => d.device_id));
  return (selection?.object_ids ?? []).filter((id) => known.has(id));
}

/** Clé de traduction du type d'appareil `kind` (`elec-kind-*`). */
export function kindKey(kind) {
  return `elec-kind-${String(kind).replaceAll("_", "-")}`;
}

/**
 * Schéma unifilaire en SVG : le dessin de `elec.panel.diagram` est en mm papier, y vers le haut ;
 * le SVG a y vers le bas, d'où le retournement.
 */
export function svgDiagram(diagram) {
  const [x0, y0, x1, y1] = diagram.bbox;
  return {
    viewBox: `${x0} ${-y1} ${x1 - x0} ${y1 - y0}`,
    lines: diagram.lines.map((l) => ({ x1: l.a[0], y1: -l.a[1], x2: l.b[0], y2: -l.b[1] })),
    texts: diagram.texts.map((t) => ({ x: t.at[0], y: -t.at[1], size: t.height_mm, text: t.text })),
  };
}
