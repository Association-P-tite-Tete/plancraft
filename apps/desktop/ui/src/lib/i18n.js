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
