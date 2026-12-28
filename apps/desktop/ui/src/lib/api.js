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

/** Évènement : la webview nommée reçoit le focus du clavier (S14.14). */
export const FOCUS_REGION = "plancraft://focus-region";

/** Évènement : fichiers déposés sur le panneau latéral du bureau (S24.19). */
export const SIDE_DROP = "plancraft://side-drop";
/** Intervalle de lecture de l'état d'une tâche longue, en millisecondes. */
const TASK_POLL_MS = 150;

/** Suit la tâche d'état `s` jusqu'à sa fin ; rend la sortie de la commande. */
async function followTask(s, onstatus = () => {}) {
  while (s.state === "running") {
    onstatus(s);
    await new Promise((r) => setTimeout(r, TASK_POLL_MS));
    s = await backend.call("ui_task_status");
  }
  if (s.state !== "done") {
    // `reason` : cause stable d'un échec, quand la commande en donne une (S14.25).
    throw { ...(s.error ?? { code: s.state, message: "" }), reason: s.reason ?? undefined };
  }
  return s.output;
}

export const api = {
  state: () => backend.call("ui_state"),
  // `byKeyboard` : au bureau, la vue qui prend le clavier ne montre son cadre et ses touches
  // qu'à qui a choisi l'outil sans souris.
  setTool: (name) =>
    backend.call("ui_set_tool", document.activeElement?.matches(":focus-visible") ? { name, byKeyboard: true } : { name }),
  setToolParam: (name, value) => backend.call("ui_set_tool_param", { name, value }),
  typeLength: (text) => backend.call("ui_type_length", { text }),
  /** Champ de texte en place (S24.10) : texte validé, ou abandon. */
  annotationText: (text) => backend.call("ui_annotation_text", { text }),
  cancelText: () => backend.call("ui_cancel_text"),
  applyTool: () => backend.call("ui_apply_tool"),
  setMode: (mode) => backend.call("ui_set_mode", { mode }),
  setLevel: (levelId) => backend.call("ui_set_level", { levelId }),
  setViewPhase: (phase) => backend.call("ui_set_view_phase", { phase }),
  sheetPlace: (kind, id) => backend.call("ui_sheet_place", { kind, id }),
  setProperty: (field, value) => backend.call("ui_set_property", { field, value }),
  logRows: (from, to) => backend.call("ui_log_rows", { from, to }),
  journalRows: (from, to) => backend.call("ui_journal_rows", { from, to }),
  undoTo: (opId) => backend.call("ui_undo_to", { opId }),
  hoverOp: (opId) => backend.call("ui_hover_op", { opId }),
  /** Surligne des objets dans la vue (survol d'un circuit du panneau Tableau, S24.8). */
  hoverIds: (ids) => backend.call("ui_hover_ids", { ids }),
  action: (name) => backend.call("ui_action", { name }),
  library: (query, category) => backend.call("ui_library", { query, category }),
  thumbnail: (itemId, size) => backend.call("ui_thumbnail", { itemId, size }),
  blocks: () => backend.call("ui_blocks"),
  saveBlock: (name) => backend.call("ui_save_block", { name }),
  switchVariant: (variantId) => backend.call("ui_switch_variant", { variantId }),
  compareVariants: (variantIds, width, height) =>
    backend.call("ui_compare_variants", { variantIds, width, height }),
  replaceAll: (target, scope) => backend.call("ui_replace_all", { target, scope }),
  prefs: () => backend.call("ui_prefs"),
  setPref: (key, value) => backend.call("ui_set_pref", { key, value }),
  resetPrefs: (keys) => backend.call("ui_reset_prefs", { keys }),
  // Proposition en attente et demande à l'assistant (S14.13).
  openAsk: (open) => backend.call("ui_open_ask", { open }),
  ask: (text) => backend.call("ui_ask", { text }),
  applyProposal: (id) => backend.call("ui_apply_proposal", { id }),
  discardProposal: (id) => backend.call("ui_discard_proposal", { id }),
  reviseProposal: (id, step, name, value) =>
    backend.call("ui_revise_proposal", { id, step, name, value }),
  /** Objet 3D déposé : `{ name, category, license }` l'importe, `null` y renonce. */
  importModel: (answers) => backend.call("ui_import_model", { answers }),
  /** Écran d'accueil (S25.1) : récents, gabarits, pays et valeurs par défaut de l'assistant. */
  home: () => backend.call("ui_home"),
  createProject: (answers) => backend.call("ui_create_project", { answers }),
  forgetRecent: (path) => backend.call("ui_forget_recent", { path }),
  openKept: (projectId, archiveId) => backend.call("ui_open_kept", { projectId, archiveId }),
  openRecent: (path) => backend.call("ui_open_recent", { path }),
  /** Appel générique d'un panneau (S24.2) : une commande du registre, sa sortie JSON. */
  call: (command, args = {}) => backend.call("ui_call", { command, args }),
  /** Tâche longue d'un panneau (S24.15) : même commande que `call`, hors du fil de l'interface.
   *  `onstatus({ percent, message })` suit la progression ; rend la sortie de la commande. */
  task: async (command, args = {}, onstatus = () => {}) =>
    followTask(await backend.call("ui_task_start", { command, args }), onstatus),
  /** État de la tâche en cours, et suite d'une tâche lancée avant l'ouverture du panneau. */
  taskStatus: () => backend.call("ui_task_status"),
  followTask,
  cancelTask: () => backend.call("ui_task_cancel"),
  /** F1 (S25.4) : panneau Aide ouvert sur l'aide du contexte ; `panel` a le focus. */
  help: (panel) => backend.call("ui_help", { panel: panel ?? null }),
  /** Lien vers le guide publié en ligne (S25.4/REQ-08). */
  openUrl: (url) => backend.call("ui_open_url", { url }),
  /** Fichier montré dans le Finder, l'Explorateur ou le gestionnaire de fichiers. */
  reveal: (path) => backend.call("ui_reveal", { path }),
  /** Faux dans le navigateur, qui télécharge le fichier sans dire où. */
  canReveal: () => backend.reveals !== false,
  /** Touche passée à la vue de dessin par un panneau (S14.14/REQ-01). */
  key: (key) => backend.call("ui_key", { key }),
  /** F6 dans une webview (S14.14/REQ-01) : focus à la zone suivante de la fenêtre. */
  focusRegion: (from, back) => backend.call("ui_focus_region", { from, back }),
  /** Taille du texte mesurée dans la page (S14.14/REQ-06). */
  textScale: (pixels) => backend.call("ui_text_scale", { pixels }),
  onFocusRegion: (handler) => backend.listen(FOCUS_REGION, handler),
  /** Dépôt du bureau sur le panneau latéral : `{ paths, x, y }` en pixels physiques. */
  onSideDrop: (handler) => backend.listen(SIDE_DROP, handler),
  openDropped: (paths) => backend.call("ui_open_dropped", { paths }),
  onRefresh: (handler) => backend.listen(REFRESH, handler),
};

/**
 * Fenêtres Imprimer et Exporter (S24.16) : la coquille choisit le chemin (dialogue
 * d'enregistrement du système, ou téléchargement dans le navigateur) et imprime.
 */
export const exporter = {
  dialog: () => backend.call("ui_export_dialog"),
  start: (request) => backend.call("ui_export", { request }),
  status: () => backend.call("ui_export_status"),
  cancel: () => backend.call("ui_export_cancel"),
  /** `true` si le PDF s'ouvre dans le lecteur du système, qui l'imprime. */
  print: (sheetIds) => backend.call("ui_print", { sheetIds }),
  /** Image d'une feuille de `width` pixels : `{ png_base64 }`. */
  sheetImage: (id, width) => api.call("view.render", { view: id, width }),
  /** Passe de la fenêtre Exporter à la fenêtre Imprimer. */
  openPrint: () => api.action("print"),
  close: () => backend.call("ui_close_dialog"),
};
