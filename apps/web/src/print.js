// Exporter et imprimer dans le navigateur (S24.16/REQ-05, REQ-10) : le cœur écrit le fichier
// dans sa mémoire, la page le télécharge ; l'impression ouvre le PDF de `export.pdf` dans un
// cadre caché et appelle le dialogue d'impression du navigateur. Rien ne part vers un serveur.
import { exportTarget, fileName } from "../../shared/ui/export/export.js";

/** Délai avant de rendre l'adresse `blob:` d'un fichier téléchargé, en millisecondes. */
const REVOKE_MS = 60_000;

const MIME = {
  ".pdf": "application/pdf",
  ".html": "text/html",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".dxf": "image/vnd.dxf",
  ".ifc": "application/x-step",
  ".glb": "model/gltf-binary",
  ".obj": "model/obj",
  ".stl": "model/stl",
  ".3mf": "model/3mf",
  ".usdz": "model/vnd.usdz+zip",
  ".csv": "text/csv",
  ".xlsx": "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
};

/** Propose le fichier `bytes` au téléchargement sous `name`. */
export function download(bytes, name, doc = document) {
  const ext = name.slice(name.lastIndexOf(".")).toLowerCase();
  const url = URL.createObjectURL(new Blob([bytes], { type: MIME[ext] ?? "application/octet-stream" }));
  const a = doc.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), REVOKE_MS);
  return url;
}

/**
 * @param app cœur WebAssembly (`file`)
 * @param raw appel du cœur (`backend.raw`)
 * @param {(() => Worker) | null} openWorker ouvre un worker d'export (`export.worker.js`) ; sans
 *   lui, l'export se fait dans la page
 * @param module module WebAssembly compilé, partagé avec le worker
 */
export function pagePrinter(app, raw, { doc = document, openWorker = null, module = null } = {}) {
  /** Worker de l'export en cours. */
  let worker = null;
  /** Nom du fichier téléchargé par le dernier export. */
  let saved = null;

  function stop() {
    worker?.terminate();
    worker = null;
  }

  /** Export dans un worker (S14.22/REQ-11) : rend l'état « en cours » ; la suite se lit par
   *  `ui_export_status`, le fichier est téléchargé à la fin. */
  function exportInWorker(request, name, path) {
    const w = openWorker();
    let detached;
    try {
      detached = raw("web_export_detach", { request });
    } catch (e) {
      w.terminate();
      throw e;
    }
    worker = w;
    const finish = (result, bytes) => {
      if (worker !== w) return;
      stop();
      const status = raw("web_export_finish", { request, ...result });
      if (status.state === "done" && bytes) download(bytes, name, doc);
    };
    w.onmessage = ({ data }) => {
      if (worker !== w) return;
      if ("percent" in data) raw("web_export_progress", data);
      else if ("error" in data) finish({ error: data.error });
      else finish({ output: data.output }, data.bytes);
    };
    w.onerror = (e) => finish({ error: e.message ?? "" });
    const files = [
      [detached.project, app.takeFile(detached.project)],
      ...detached.data.map((key) => [key, app.file(key)]),
    ].filter(([, bytes]) => bytes);
    w.postMessage(
      {
        module,
        files,
        task: detached.task,
        path,
        lang: raw("ui_state").lang,
        prefs: raw("web_preferences"),
      },
      files.map(([, bytes]) => bytes.buffer),
    );
    return detached.status;
  }

  /** Annule l'export en cours : le worker s'arrête, aucun fichier n'est rendu (REQ-11). */
  function cancelExport() {
    stop();
    raw("ui_export_cancel");
  }

  /** Lance l'export puis télécharge le fichier (REQ-05). */
  function exportFile(request) {
    const dialog = raw("ui_export_dialog");
    const { format, stem } = exportTarget(dialog, request.format);
    // Dossier (S14.17) : la page ne rend que le fichier à ouvrir, qui se suffit.
    const target = `/export/${fileName(stem, format, request.options)}`;
    const entry = format?.folder?.entry;
    const path = entry ? `${target}/${entry}` : target;
    const name = entry ? fileName(stem, { extensions: [entry.slice(entry.lastIndexOf("."))] }) : target.slice("/export/".length);
    saved = name;
    if (openWorker && module) return exportInWorker({ ...request, path: target }, name, path);
    const status = raw("ui_export_start", { request: { ...request, path: target } });
    if (status.state === "done") {
      const bytes = app.file(path);
      if (bytes) download(bytes, name, doc);
    }
    return exportStatus();
  }

  /** État de l'export : `path` est le fichier téléchargé, pas le dossier écrit dans le cœur. */
  function exportStatus() {
    const status = raw("ui_export_status");
    return status.state === "done" && saved ? { ...status, path: saved } : status;
  }

  /** PDF des feuilles cochées, imprimé par le navigateur (REQ-10). */
  function print(sheetIds) {
    const dialog = raw("ui_export_dialog");
    const path = `/print/${fileName(dialog.file_stem, { extensions: [".pdf"] })}`;
    raw("web_print", { path, sheetIds: sheetIds ?? null });
    const bytes = app.file(path);
    const url = URL.createObjectURL(new Blob([bytes], { type: "application/pdf" }));
    const frame = doc.createElement("iframe");
    // Hors de l'écran mais affiché : un cadre `display: none` ne s'imprime pas partout.
    frame.style.cssText = "position: fixed; right: 100%; width: 1px; height: 1px; border: 0;";
    frame.ariaHidden = "true";
    frame.dataset.print = "";
    frame.src = url;
    frame.addEventListener("load", () => {
      frame.contentWindow?.focus();
      frame.contentWindow?.print();
      setTimeout(() => {
        frame.remove();
        URL.revokeObjectURL(url);
      }, REVOKE_MS);
    });
    doc.body.append(frame);
    return frame;
  }

  /** Télécharge un fichier écrit dans la mémoire du cœur, sous son nom sans dossier. */
  function downloadFile(path) {
    const bytes = app.file(path);
    if (bytes) download(bytes, path.split(/[\\/]/).pop(), doc);
  }

  return { exportFile, exportStatus, cancelExport, print, downloadFile };
}
