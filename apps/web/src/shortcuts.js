// Raccourcis des menus dans la page (S25.3) : le navigateur garde pour lui certains raccourcis
// (Ctrl+N, Ctrl+W, zoom). La page suit ceux qu'il cède, et tout raccourci choisi par l'utilisateur.

/** Raccourcis par défaut que le navigateur laisse à la page. */
const YIELDED = new Set(["open", "save", "save_as", "export", "print", "undo", "redo", "prefs"]);

/** Entrées de menu sans effet dans une page : fenêtre, onglet et rapports de l'application. */
export const DESKTOP_ONLY = new Set(["quit", "close_tab", "crash_reports", "compare_variants", "update_check"]);

/** Entrée de menu du raccourci `shortcut`, parmi `shortcuts` (`ui_state.status`), ou `null`. */
export function pageAction(shortcut, shortcuts) {
  const hit = shortcut && shortcuts?.find((s) => s.shortcut === shortcut);
  if (!hit || DESKTOP_ONLY.has(hit.action)) return null;
  return hit.changed || YIELDED.has(hit.action) ? hit.action : null;
}
