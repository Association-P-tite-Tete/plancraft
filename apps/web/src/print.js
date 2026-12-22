// Exporter et imprimer dans le navigateur (S24.16/REQ-05, REQ-10) : le cœur écrit le fichier
// dans sa mémoire, la page le télécharge ; l'impression ouvre le PDF de `export.pdf` dans un
// cadre caché et appelle le dialogue d'impression du navigateur. Rien ne part vers un serveur.
import { fileName } from "../../shared/ui/export/export.js";

/** Délai avant de rendre l'adresse `blob:` d'un fichier téléchargé, en millisecondes. */
const REVOKE_MS = 60_000;

const MIME = {
  ".pdf": "application/pdf",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".dxf": "image/vnd.dxf",
  ".ifc": "application/x-step",
  ".glb": "model/gltf-binary",
  ".obj": "model/obj",
  ".stl": "model/stl",
  ".3mf": "model/3mf",
  ".usdz": "model/vnd.usdz+zip",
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
 */
export function pagePrinter(app, raw, doc = document) {
  /** Lance l'export dans le cœur puis télécharge le fichier (REQ-05). */
  function exportFile(request) {
    const dialog = raw("ui_export_dialog");
    const format = dialog.formats.find((f) => f.id === request.format);
    const name = fileName(dialog.file_stem, format, request.options);
    const path = `/export/${name}`;
    const status = raw("ui_export_start", { request: { ...request, path } });
    if (status.state === "done") {
      const bytes = app.file(path);
      if (bytes) download(bytes, name, doc);
    }
    return status;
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

  return { exportFile, print };
}
