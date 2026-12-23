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

// Types déjà nommés par leur domaine : ouverture, appareil électrique ou sanitaire, usage de pièce.
const KINDS = ["opening-kind-", "elec-kind-", "plumb-fixture-kind-", "room-usage-"];

/** Libellé d'une valeur de liste fermée : clé de l'inspecteur, sinon nom du type dans son domaine. */
export function valueLabel(t, value, fallback) {
  const v = String(value);
  const keys = [`inspector-value-${v}`, ...KINDS.flatMap((k) => [k + v.replaceAll("_", "-"), k + v])];
  const key = keys.find((k) => t(k) !== k);
  return key ? t(key) : fallback;
}
