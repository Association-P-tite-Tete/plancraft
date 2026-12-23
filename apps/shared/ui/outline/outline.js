// Liste des objets du niveau (S14.14/REQ-08) : fonctions pures du panneau.
import { label } from "../../../desktop/ui/src/lib/i18n.js";

/** Nombre d'objets lus à la fois. */
export const PAGE = 500;

/** Nom d'une catégorie d'objet, dans la langue de l'interface. */
export function categoryName(t, category) {
  return label(t, `inspector-category-${category}`, category);
}

/** Libellé d'un objet : catégorie, nom s'il en a un, longueur ou largeur en millimètres. */
export function objectLabel(t, object, lang = undefined) {
  const parts = [categoryName(t, object.category)];
  const { name, length, width } = object.props ?? {};
  if (name) parts.push(name);
  const size = length ?? width;
  if (typeof size === "number") {
    parts.push(t("a11y-outline-size", { size: Math.round(size).toLocaleString(lang) }));
  }
  return parts.join(" · ");
}

/** Catégories présentes, dans l'ordre de la liste, avec leur nombre d'objets. */
export function categories(counts = {}) {
  return Object.entries(counts)
    .filter(([, n]) => n > 0)
    .map(([id, count]) => ({ id, count }));
}

/** Position suivante dans une liste de `n` lignes selon la touche, ou `null`. */
export function move(key, at, n) {
  if (n === 0) return null;
  const to = {
    ArrowDown: Math.min(at + 1, n - 1),
    ArrowUp: Math.max(at - 1, 0),
    Home: 0,
    End: n - 1,
    PageDown: Math.min(at + 10, n - 1),
    PageUp: Math.max(at - 10, 0),
  }[key];
  return to ?? null;
}
