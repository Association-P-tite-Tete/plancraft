// Fichiers de l'application navigateur (S14.2/REQ-03, REQ-04) : ouvrir depuis le disque,
// enregistrer sur le disque (sélecteur de fichier du navigateur, sinon téléchargement) et
// garder chaque projet enregistré dans le navigateur. Le cœur lit et écrit en mémoire ; rien
// ne part vers un serveur.
const EXT = ".plancraft";
/** Fichiers à importer (S25.9) : formats lus par le registre, reconnus ensuite par le contenu. */
const IMPORTS = [".dxf", ".dwg", ".pdf", ".png", ".jpg", ".jpeg", ".tif", ".tiff", ".webp", ".gltf", ".glb", ".obj"];
const TYPES = [
  { description: "PlanCraft", accept: { "application/octet-stream": [EXT] } },
  { description: "Plans, images, modèles 3D", accept: { "application/octet-stream": IMPORTS } },
];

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

  /**
   * Ouvre ou importe un fichier par `file.open_any` (S25.9/REQ-10) : même parcours que le
   * bureau. Rend la sortie de la commande.
   */
  async function load(name, bytes) {
    const path = `/${name}`;
    app.putFile(path, bytes);
    const out = backend().raw("web_open_any", { path });
    if (out.action === "opened" || out.created) backend().raw("ui_action", { name: "fit" });
    return out;
  }

  /**
   * Fichiers déposés sur la page (S25.9/REQ-07) : un appel de `file.open_any` par fichier, dans
   * l'ordre. Rend un résultat par fichier : `{ name, out }` ou `{ name, error }`.
   */
  async function drop(list) {
    const results = [];
    for (const file of list) {
      try {
        const out = await load(file.name, new Uint8Array(await file.arrayBuffer()));
        // Projet ouvert depuis le dépôt : pas de fichier du disque où réenregistrer.
        if (out.action === "opened") handle = null;
        results.push({ name: file.name, out });
      } catch (e) {
        results.push({ name: file.name, error: e?.message ?? String(e) });
      }
    }
    return results;
  }

  function pickFile() {
    if (window.showOpenFilePicker) {
      return window.showOpenFilePicker({ types: TYPES }).then(async ([h]) => {
        const file = await h.getFile();
        file.handle = h;
        return file;
      });
    }
    // Champ de fichier caché, posé dans la page le temps du choix. Un choix annulé laisse la
    // promesse en attente : le champ est retiré au choix suivant.
    picker?.remove();
    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = [EXT, ...IMPORTS].join(",");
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
      handle = await window.showSaveFilePicker({ suggestedName: name, types: TYPES.slice(0, 1) });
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
      const out = await load(file.name, new Uint8Array(await file.arrayBuffer()));
      // Fichier du disque gardé pour « Enregistrer » seulement quand c'est le projet ouvert :
      // un plan importé ne doit jamais être écrasé.
      if (out.action === "opened") handle = file.handle ?? null;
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

  async function openStored(name) {
    handle = null;
    await load(name, await storage.get(name));
  }

  return { run, openStored, load, drop };
}
