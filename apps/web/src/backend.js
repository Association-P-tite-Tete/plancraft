// Pont entre les panneaux du bureau et le cœur WebAssembly (S14.2/REQ-02). Les panneaux
// appellent les mêmes noms que la coquille du bureau (`ui_state`, `ui_set_tool`…) ; ce pont les
// passe à `app.call`, prévient les panneaux après chaque changement et redemande l'image de la
// vue. Ouvrir et enregistrer passent par la page (`files`), le reste par le cœur.

import { SIDE_DROP } from "../../desktop/ui/src/lib/api.js";
import { platform } from "../../shared/ui/a11y/keys.js";
import { isGuideUrl } from "../../shared/ui/help/help.js";

/** Appels sans effet sur l'état : ni rafraîchissement des panneaux, ni nouvelle image. */
const READS = new Set([
  "ui_state",
  "ui_log_rows",
  "ui_journal_rows",
  "ui_library",
  "ui_blocks",
  "ui_prefs",
  "ui_home",
  "ui_export_dialog",
  "ui_export_status",
  "ui_export_cancel",
  "ui_task_start",
  "ui_task_status",
  "ui_task_cancel",
  "web_fan",
  "web_probe",
  "web_project_id",
  "web_copy",
]);

/** Actions des boutons qui demandent un fichier : traitées par la page. */
const FILE_ACTIONS = new Set(["open", "save", "save_as", "close"]);

/** Dialogues ouverts par la page : Exporter, Imprimer (S24.16), À propos. */
const DIALOGS = new Set(["export", "print", "about"]);

/**
 * @param {{ call(name: string, args: string): string }} app cœur WebAssembly
 * @param {{ redraw(): void, file(action: string): Promise<unknown>, openRecent?(path: string): Promise<unknown>,
 *   dialog?(name: string | null): void, exportFile?(request: object): object, cancelExport?(): void,
 *   print?(sheetIds: string[] | null): unknown, startTask?(command: string, args: object): object,
 *   cancelTask?(): void, download?(path: string): void }} page
 */
export function webBackend(app, page) {
  const listeners = new Set();
  let pending = false;

  function changed() {
    page.redraw();
    if (pending) return;
    pending = true;
    queueMicrotask(() => {
      pending = false;
      for (const h of [...listeners]) h({ payload: null });
    });
  }

  function raw(name, args) {
    try {
      return JSON.parse(app.call(name, JSON.stringify(args ?? {})));
    } catch (e) {
      // Erreur du cœur : `{ code, message }`, rendue aux panneaux comme une erreur.
      if (e && typeof e === "object" && "message" in e) {
        const err = new Error(e.message);
        err.code = e.code;
        throw err;
      }
      throw e;
    }
  }

  async function call(name, args) {
    // Récent du navigateur (S25.1/REQ-13) : projet gardé dans le stockage de l'origine.
    if (name === "ui_open_recent" && page.openRecent) {
      const out = await page.openRecent(args.path);
      changed();
      return out;
    }
    // Lien vers le guide en ligne (S25.4) : la page l'ouvre dans un nouvel onglet.
    if (name === "ui_open_url") {
      if (isGuideUrl(args?.url)) globalThis.open?.(args.url, "_blank", "noopener");
      return null;
    }
    // Fenêtres Imprimer et Exporter (S24.16) : ouvert, fermé, fichier et impression par la page.
    if (name === "ui_action" && DIALOGS.has(args?.name)) {
      page.dialog?.(args.name);
      return null;
    }
    // Aide-mémoire des raccourcis (S25.3) : calculé dans la page, puis téléchargé.
    if (name === "ui_action" && args?.name === "cheatsheet") {
      const file = raw("ui_state").strings["keymap-cheatsheet-file"];
      return call("ui_call", { command: "keymap.cheatsheet", args: { path: `/${file}.pdf`, platform: platform() } });
    }
    if (name === "ui_close_dialog") {
      page.dialog?.(null);
      return null;
    }
    if (name === "ui_export") return page.exportFile(args.request);
    if (name === "ui_export_status" && page.exportStatus) return page.exportStatus();
    if (name === "ui_export_cancel" && page.cancelExport) {
      page.cancelExport();
      return null;
    }
    // Tâche longue d'un panneau (S24.15), calculée dans un worker par la page.
    if (name === "ui_task_start" && page.startTask) return page.startTask(args.command, args.args ?? {});
    if (name === "ui_task_cancel" && page.cancelTask) {
      page.cancelTask();
      return null;
    }
    if (name === "ui_print") {
      page.print(args?.sheetIds ?? null);
      return null;
    }
    if (name === "ui_action" && FILE_ACTIONS.has(args?.name)) {
      const out = await page.file(args.name);
      changed();
      return out;
    }
    // Appel générique d'un panneau (S24.2) : seule une commande d'écriture prévient les
    // panneaux, sinon un panneau qui relit sur rafraîchissement bouclerait.
    const writes = name === "ui_call" ? raw("web_writes", { command: args?.command }) : !READS.has(name);
    try {
      const out = raw(name, args);
      // Fichier écrit par un panneau (métrés, tantièmes, dossier) : le navigateur n'a pas de
      // disque, la page le propose au téléchargement comme un export du menu.
      if (name === "ui_call" && page.download) for (const path of raw("web_written")) page.download(path);
      return out;
    } finally {
      if (writes) changed();
    }
  }

  return {
    reveals: false,
    call,
    raw,
    changed,
    listen: async (name, handler) => {
      // La page reçoit les dépôts elle-même (évènement `drop` du navigateur).
      if (name === SIDE_DROP) return () => {};
      listeners.add(handler);
      return () => listeners.delete(handler);
    },
  };
}
