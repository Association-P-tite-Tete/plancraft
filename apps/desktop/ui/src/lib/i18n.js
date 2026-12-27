// Textes de l'interface (S14.1/REQ-10) : catalogue de la langue choisie par l'application,
// clés `app-*`, `menu-*`, `inspector-*`, `dialog-unsaved-*`, `tool-*`, `status-*`, `log-*`.
// Une clé absente s'affiche telle quelle (repérable) ; `{ $nom }` reçoit le paramètre.
export function translator(strings) {
  return (key, params = {}) => {
    const text = strings?.[key];
    if (text === undefined) return key;
    return text.replace(/\{\s*\$([a-z_]+)\s*\}/g, (_, name) =>
      params[name] === undefined ? "" : String(params[name]),
    );
  };
}

/** Libellé d'une catégorie, d'un champ ou d'une valeur, avec repli. */
export function label(t, key, fallback) {
  const s = t(key);
  return s === key ? fallback : s;
}

// Types déjà nommés par leur domaine, d'après la commande dont on montre un champ : la même valeur
// (`wc`, `water_heater`) n'a pas le même nom pour une pièce, un appareil sanitaire ou électrique.
const KINDS = {
  door: "opening-kind-",
  window: "opening-kind-",
  opening: "opening-kind-",
  elec: "elec-kind-",
  plumb: "plumb-fixture-kind-",
  hvac: "hvac-type-",
  room: "room-usage-",
  sketch: "room-usage-",
  lot: "lot-kind-",
  defect: "defect-kind-",
  "elec.circuit": "elec-circuit-usage-",
  "kitchen.appliance": "kitchen-appliance-kind-",
  "kitchen.cutout": "kitchen-appliance-kind-",
  "kitchen.cabinet": "kitchen-cabinet-kind-",
  roof: "roof-shape-",
  dormer: ["dormer-kind-", "dormer-placement-"],
  roof_window: "roof-window-operation-",
  slab_opening: "slab-opening-usage-",
  "plumb.pipe": "plumb-connection-",
  "site.feature": "tool-site-",
  schedule: "schedule-category-",
};
const ALL_KINDS = [...new Set(Object.values(KINDS).flat())];

/**
 * Libellé d'une valeur de liste fermée d'un champ de `command` : nom du type dans son domaine
 * (le préfixe de commande le plus précis), sinon clé de l'inspecteur, sinon, pour une commande sans
 * domaine connu, nom trouvé dans un autre domaine, sinon `fallback`.
 */
export function valueLabel(t, command, value, fallback) {
  const v = String(value);
  const [domain, object] = String(command).split(".");
  const kind = KINDS[`${domain}.${object}`] ?? KINDS[domain];
  const named = (prefix) => [prefix + v.replaceAll("_", "-"), prefix + v];
  const keys = [...(kind ? [kind].flat().flatMap(named) : []), `inspector-value-${v}`, ...(kind ? [] : ALL_KINDS.flatMap(named))];
  const key = keys.find((k) => t(k) !== k);
  return key ? t(key) : fallback;
}
