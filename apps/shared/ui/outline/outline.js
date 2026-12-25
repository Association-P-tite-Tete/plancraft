// Objets en arborescence (S24.22) : fonctions pures du panneau. L'arbre vient de `project.tree`,
// rien n'est rangé ici.

/** Icône des branches principales, celle du métier dans le rail. */
export const ICONS = {
  structure: "metier-structure",
  openings: "metier-door",
  rooms: "metier-rooms",
  electricity: "metier-outlet",
  water: "metier-drop",
  kitchen_bath: "metier-kitchen",
  furniture: "metier-furniture",
  roof: "metier-roof",
};

const kids = (node) => node.children ?? [];

/**
 * Lignes à l'écran, de haut en bas : `{node, level, parent, pos, size, expanded}`. `open` : lignes
 * dépliées ; `all` : tout déplier (recherche en cours).
 */
export function rows(nodes, open, all = false) {
  const out = [];
  const walk = (list, level, parent) => {
    list.forEach((node, i) => {
      const branch = kids(node).length > 0;
      const expanded = branch ? all || open.has(node.id) : undefined;
      const at = out.length;
      out.push({ node, level, parent, pos: i + 1, size: list.length, expanded });
      if (expanded) walk(kids(node), level + 1, at);
    });
  };
  walk(nodes, 1, -1);
  return out;
}

/** Lignes à déplier pour voir l'objet `id`, de la racine à son parent ; `null` s'il est absent. */
export function pathTo(nodes, id) {
  for (const node of nodes) {
    if (node.object_id === id) return [];
    const below = pathTo(kids(node), id);
    if (below) return [node.id, ...below];
  }
  return null;
}

/** La ligne est un objet entier, pas une partie (lucarne d'un toit). */
export const isObject = (node) => !!node.object_id && node.object_id === node.id;

/** Objets sous la ligne `node`, elle comprise. */
export function objectIds(node) {
  const own = isObject(node) ? [node.id] : [];
  return own.concat(kids(node).flatMap(objectIds));
}

/** Pas de la touche Page préc. et Page suiv. */
const PAGE = 10;

/**
 * Effet d'une touche sur l'arbre (modèle ARIA `tree`), à la ligne `at` : `{at}` déplace, `{open}`
 * déplie, `{close}` replie, `null` : touche sans effet. `all` : tout reste déplié (recherche en
 * cours), la flèche gauche remonte.
 */
export function press(key, list, at, all = false) {
  const row = list[at];
  if (!row) return null;
  const last = list.length - 1;
  switch (key) {
    case "ArrowDown":
      return { at: Math.min(at + 1, last) };
    case "ArrowUp":
      return { at: Math.max(at - 1, 0) };
    case "PageDown":
      return { at: Math.min(at + PAGE, last) };
    case "PageUp":
      return { at: Math.max(at - PAGE, 0) };
    case "Home":
      return { at: 0 };
    case "End":
      return { at: last };
    case "ArrowRight":
      if (row.expanded === false) return { open: row.node.id };
      return { at: row.expanded ? at + 1 : at };
    case "ArrowLeft":
      if (row.expanded && !all) return { close: row.node.id };
      return { at: Math.max(row.parent, 0) };
    default:
      return null;
  }
}
