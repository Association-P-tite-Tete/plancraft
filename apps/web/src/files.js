// Fichiers de l'application navigateur (S14.2/REQ-03, REQ-04) : ouvrir depuis le disque,
// enregistrer sur le disque (sélecteur de fichier du navigateur, sinon téléchargement) et
// garder chaque projet enregistré dans le navigateur. Le cœur lit et écrit en mémoire ; rien
// ne part vers un serveur.
const EXT = ".plancraft";
const MIME = { pdf: "application/pdf", dxf: "image/vnd.dxf", svg: "image/svg+xml", png: "image/png" };
const TYPES = [{ description: "PlanCraft", accept: { "application/octet-stream": [EXT] } }];

/**
 * @param app cœur WebAssembly (`putFile`, `file`)
 * @param backend fonction rendant le pont des panneaux (`raw`)
 * @param storage stockage du navigateur (storage.js)
 * @param onstored appelé quand la liste des projets gardés change
 */
export function pageFiles(app, backend, storage, onstored = () => {}) {
  /** Fichier du disque où enregistrer (sélecteur de fichier), une fois choisi. */
  let handle = null;
  /** Champ de choix de fichier en cours. */
  let picker = null;

  const status = () => backend().raw("ui_state").status;

  async function load(name, bytes) {
    const path = `/${name}`;
    app.putFile(path, bytes);
    backend().raw("web_open", { path });
    backend().raw("ui_action", { name: "fit" });
  }

  function pickFile() {
    if (window.showOpenFilePicker) {
      return window.showOpenFilePicker({ types: TYPES }).then(async ([h]) => {
        handle = h;
        return h.getFile();
      });
    }
    // Champ de fichier caché, posé dans la page le temps du choix. Un choix annulé laisse la
    // promesse en attente : le champ est retiré au choix suivant.
    picker?.remove();
    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = EXT;
      input.hidden = true;
      input.addEventListener("change", () => {
        if (!input.files[0]) return;
        input.remove();
        resolve(input.files[0]);
      });
      picker = input;
      document.body.append(input);
      input.click();
    });
  }

  /** Écrit le projet dans le cœur puis rend ses octets et son nom. */
  function write() {
    const s = status();
    const name = storage.fileName(s.path ? s.path.split("/").pop() : s.project);
    const path = `/${name}`;
    backend().raw("web_save", { path });
    return { name, bytes: app.file(path) };
  }

  async function toDisk(name, bytes, ask) {
    if (!handle && ask && window.showSaveFilePicker) {
      handle = await window.showSaveFilePicker({ suggestedName: name, types: TYPES });
    }
    if (handle) {
      const w = await handle.createWritable();
      await w.write(bytes);
      await w.close();
      return;
    }
    if (ask) {
      const url = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
      const a = document.createElement("a");
      a.href = url;
      a.download = name;
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    }
  }

  async function run(action) {
    if (action === "open") {
      const file = await pickFile();
      await load(file.name, new Uint8Array(await file.arrayBuffer()));
    } else if (action === "save" || action === "save_as") {
      if (action === "save_as") handle = null;
      const { name, bytes } = write();
      // Copie gardée dans le navigateur ; un navigateur sans écriture dans son stockage privé
      // garde seulement le fichier du disque.
      if (await storage.put(name, bytes).catch(() => false)) await onstored();
      await toDisk(name, bytes, action === "save_as");
      return { path: name };
    } else if (action === "close") {
      backend().raw("web_close");
      handle = null;
    }
    return null;
  }

  /** S14.22 : exporte le projet (pdf, dxf, svg, png) par le cœur puis télécharge le fichier. */
  function exportAs(format) {
    const { path, name } = backend().raw("web_export", { format });
    const bytes = app.file(path);
    const url = URL.createObjectURL(new Blob([bytes], { type: MIME[format] ?? "application/octet-stream" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = name;
    a.dataset.export = format;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    return { name, size: bytes.length };
  }

  async function openStored(name) {
    handle = null;
    await load(name, await storage.get(name));
  }

  return { run, openStored, load, exportAs };
}
