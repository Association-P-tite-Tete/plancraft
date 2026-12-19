// Pont entre les panneaux et l'application (S14.1). Les panneaux n'ont aucune logique métier
// (INV-2) : ils lisent l'état et demandent des actions, que l'application exécute en commandes
// du registre. `setBackend` remplace Tauri dans les tests.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

let backend = {
  call: (cmd, args) => invoke(cmd, args),
  listen: (name, handler) => listen(name, handler),
};

export function setBackend(b) {
  backend = b;
}

/** Évènement envoyé par l'application quand son état change. */
export const REFRESH = "plancraft://refresh";

export const api = {
  state: () => backend.call("ui_state"),
  setTool: (name) => backend.call("ui_set_tool", { name }),
  setToolParam: (name, value) => backend.call("ui_set_tool_param", { name, value }),
  typeLength: (text) => backend.call("ui_type_length", { text }),
  applyTool: () => backend.call("ui_apply_tool"),
  setMode: (mode) => backend.call("ui_set_mode", { mode }),
  setLevel: (levelId) => backend.call("ui_set_level", { levelId }),
  setViewPhase: (phase) => backend.call("ui_set_view_phase", { phase }),
  setProperty: (field, value) => backend.call("ui_set_property", { field, value }),
  logRows: (from, to) => backend.call("ui_log_rows", { from, to }),
  journalRows: (from, to) => backend.call("ui_journal_rows", { from, to }),
  undoTo: (opId) => backend.call("ui_undo_to", { opId }),
  hoverOp: (opId) => backend.call("ui_hover_op", { opId }),
  action: (name) => backend.call("ui_action", { name }),
  library: (query, category) => backend.call("ui_library", { query, category }),
  thumbnail: (itemId, size) => backend.call("ui_thumbnail", { itemId, size }),
  blocks: () => backend.call("ui_blocks"),
  saveBlock: (name) => backend.call("ui_save_block", { name }),
  replaceAll: (target, scope) => backend.call("ui_replace_all", { target, scope }),
  /** Appel générique d'un panneau (S24.2) : une commande du registre, sa sortie JSON. */
  call: (command, args = {}) => backend.call("ui_call", { command, args }),
  onRefresh: (handler) => backend.listen(REFRESH, handler),
};

/**
 * Dialogue Exporter et imprimer (S24.16) : la coquille choisit le chemin (dialogue
 * d'enregistrement du système, ou téléchargement dans le navigateur) et imprime.
 */
export const exporter = {
  dialog: () => backend.call("ui_export_dialog"),
  start: (request) => backend.call("ui_export", { request }),
  status: () => backend.call("ui_export_status"),
  cancel: () => backend.call("ui_export_cancel"),
  print: (sheetIds) => backend.call("ui_print", { sheetIds }),
  close: () => backend.call("ui_close_dialog"),
};
