// Clavier de l'interface (S14.14/REQ-01) : zones atteintes par F6 et touches de la vue de dessin.
// Fonctions pures, communes au bureau et au navigateur.

/** Éléments qui prennent le focus au clavier. */
const FOCUSABLE = [
  "button:not(:disabled)",
  "input:not(:disabled)",
  "select:not(:disabled)",
  "textarea:not(:disabled)",
  "a[href]",
  '[tabindex]:not([tabindex="-1"])',
].join(",");

/** Premier élément de `root` qui prend le focus ; celui marqué `data-region-focus` d'abord. */
export function firstFocusable(root) {
  if (!root) return null;
  if (root.matches?.(FOCUSABLE)) return root;
  return root.querySelector(`[data-region-focus]:is(${FOCUSABLE})`) ?? root.querySelector(FOCUSABLE);
}

/**
 * Zone suivante (ou précédente, `back`) après celle qui contient `active` : l'élément à mettre au
 * focus, en sautant les zones qui n'en ont pas ; `null` si aucune n'en a.
 */
export function nextRegion(regions, active, back = false) {
  const all = regions.filter(Boolean);
  const n = all.length;
  const step = back ? -1 : 1;
  const at = all.findIndex((r) => r.contains(active));
  const from = at < 0 ? (back ? 0 : -1) : at;
  for (let i = 1; i <= n; i += 1) {
    const target = firstFocusable(all[(((from + step * i) % n) + n) % n]);
    if (target) return target;
  }
  return null;
}

const NAMED = new Set(["Enter", "Escape", "Backspace", "Delete", "F9", "F10"]);

/**
 * Touche à passer à la vue de dessin, ou `null` : flèches (préfixe `Shift+` avec Maj, pas fin),
 * touches nommées et caractères. Les raccourcis avec Ctrl, Alt ou Cmd n'en sont pas.
 */
export function viewKey(e) {
  if (e.ctrlKey || e.metaKey || e.altKey) return null;
  if (/^Arrow/.test(e.key)) return e.shiftKey ? `Shift+${e.key}` : e.key;
  return NAMED.has(e.key) || [...e.key].length === 1 ? e.key : null;
}

/** Éléments qui cherchent dans leur contenu la lettre tapée. */
const TYPE_AHEAD = '[role="listbox"], [role="menu"], [role="menubar"], [role="tree"], [role="combobox"]';

/** Touches que l'élément au focus garde pour lui : une liste garde aussi les lettres. */
export function keptByControl(e, focused = null) {
  if (e.key === "Enter" || e.key === " " || /^Arrow/.test(e.key)) return true;
  return [...e.key].length === 1 && !!focused?.closest?.(TYPE_AHEAD);
}

/** Clavier Apple : Cmd remplace Ctrl. */
const isMac = () => /Mac|iPhone|iPad/.test(globalThis.navigator?.platform ?? "");

/**
 * Raccourci tapé, écrit comme dans les réglages (S25.3) : `M`, `F2`, `CmdOrCtrl+Shift+S` ; `null`
 * pour une touche de modification seule ou avec Alt, qui compose des signes sur certains claviers.
 */
export function shortcutOf(e) {
  if (e.altKey || !e.key || ["Control", "Shift", "Alt", "AltGraph", "Meta", "CapsLock", "Dead"].includes(e.key)) return null;
  const mod = e.ctrlKey || e.metaKey;
  const single = [...e.key].length === 1;
  const letter = single && /\p{L}/u.test(e.key);
  // Maj sert à produire un chiffre ou un signe sur certains claviers, et ne change pas une lettre.
  const shift = e.shiftKey && (single ? mod && letter : true);
  return `${mod ? "CmdOrCtrl+" : ""}${shift ? "Shift+" : ""}${letter ? e.key.toUpperCase() : e.key === " " ? "Space" : e.key}`;
}

/** Un raccourci à plusieurs touches ou une touche de fonction libre : seul un outil peut l'avoir pris.
 *  Les mêmes que `combo_key` au bureau, admis par `keymap.set` (`tool_shortcuts.json`). */
export function isCombo(shortcut) {
  return !!shortcut && (/^CmdOrCtrl\+(Shift\+)?[A-Z]$/.test(shortcut) || /^(CmdOrCtrl\+)?(Shift\+)?F(2|3|4|5|7|8|11|12)$/.test(shortcut));
}

const KEY_NAMES = { Shift: "keymap-key-shift", Delete: "keymap-key-delete", Escape: "keymap-key-escape" };

/** Raccourci pour l'utilisateur : Cmd sur un clavier Apple, Ctrl ailleurs, noms traduits. */
export function shortcutLabel(shortcut, t = (k) => k, mac = isMac()) {
  return shortcut
    .split("+")
    .map((k) => (k === "CmdOrCtrl" ? (mac ? "Cmd" : "Ctrl") : KEY_NAMES[k] ? t(KEY_NAMES[k]) : k))
    .join("+");
}

/** Texte d'une commande, où un raccourci garde son écriture (`CmdOrCtrl+Shift+S`), pour l'utilisateur. */
export const shortcutText = (text, t, mac = isMac()) =>
  ["CmdOrCtrl", "Shift"].reduce((s, k) => s.replaceAll(`${k}+`, `${shortcutLabel(k, t, mac)}+`), text);

/** Clavier de l'aide-mémoire. */
export const platform = () => (isMac() ? "mac" : "other");
