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
  room: "room-usage-",
};

/**
 * Libellé d'une valeur de liste fermée d'un champ de `command` : nom du type dans son domaine,
 * sinon clé de l'inspecteur, sinon `fallback`.
 */
export function valueLabel(t, command, value, fallback) {
  const v = String(value);
  const kind = KINDS[String(command).split(".")[0]];
  const keys = kind ? [kind + v.replaceAll("_", "-"), kind + v] : [];
  const key = [...keys, `inspector-value-${v}`].find((k) => t(k) !== k);
  return key ? t(key) : fallback;
}
