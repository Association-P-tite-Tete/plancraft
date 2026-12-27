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
 * @param app cœur WebAssembly (`putFile`, `file`, `takeFile`)
 * @param backend fonction rendant le pont des panneaux (`raw`)
 * @param storage stockage du navigateur (storage.js)
 * @param onstored appelé quand la liste des projets gardés change
 * @param leave rend `false` si l'utilisateur garde le projet affiché, modifié et non enregistré
 */
export function pageFiles(app, backend, storage, onstored = () => {}, leave = () => true) {
  /** Fichier du disque où enregistrer (sélecteur de fichier) et le document qu'il contient : un
   *  autre projet, créé ou ouvert ensuite, ne doit jamais l'écraser. */
  let target = null;
  /** Copie gardée dans le navigateur : son nom et le document qu'elle contient. */
  let kept = null;
  /** Champ de choix de fichier en cours. */
  let picker = null;

  const status = () => backend().raw("ui_state").status;
  const keepTarget = (file) => (target = file ? { file, doc: status().doc } : null);

  /** Format et projet d'un fichier, sans l'ouvrir ; un projet illisible lève l'erreur d'ouverture. */
  function probe(name, bytes) {
    const path = `/lecture/${name}`;
    app.putFile(path, bytes);
    try {
      const found = backend().raw("web_probe", { path });
      if (found.format === "plancraft" && !found.project) backend().raw("web_open_any", { path });
      return found;
    } finally {
      app.takeFile(path);
    }
  }

  /**
   * Nom de la copie gardée dans le navigateur : celui du projet, numéroté si un autre projet
   * l'occupe déjà. Deux « Nouveau projet » gardent ainsi chacun la leur.
   */
  async function keptName() {
    const { doc, path, project } = status();
    if (kept && kept.doc === doc && path === `/${kept.name}`) return kept.name;
    const wanted = storage.fileName(path ? path.split("/").pop() : project);
    const id = backend().raw("web_project_id");
    const names = new Set(await storage.list().catch(() => []));
    let name = wanted;
    for (let n = 2; names.has(name) && !(await holds(name, id)); n += 1) {
      name = `${wanted.slice(0, -EXT.length)} (${n})${EXT}`;
    }
    kept = { doc, name };
    return name;
  }

  /** La copie `name` est-elle celle du projet d'identifiant `project` ? */
  async function holds(name, project) {
    try {
      return probe(name, await storage.get(name)).project === project;
    } catch {
      // Copie illisible : gardée, une autre place est prise.
      return false;
    }
  }

  /**
   * Ouvre ou importe un fichier par `file.open_any` (S25.9/REQ-10) : même parcours que le
   * bureau. Rend la sortie de la commande, ou `null` si l'utilisateur garde le projet affiché.
   */
  async function load(name, bytes) {
    const path = `/${name}`;
    // Le contenu décide, pas l'extension : un projet renommé demande aussi avant de remplacer
    // celui qui est affiché.
    const { format, project } = probe(name, bytes);
    if (format === "plancraft" && project) {
      if (!leave()) return null;
      // Autre fichier du même nom : sans fermer d'abord, le cœur garderait le projet affiché.
      if (status().path === path) backend().raw("web_close");
    }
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
        if (out) results.push({ name: file.name, out });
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

  /** Écrit le projet dans le cœur sous `name` puis rend ses octets. */
  function write(name) {
    const path = `/${name}`;
    backend().raw("web_save", { path });
    return app.file(path);
  }

  async function toDisk(name, bytes, ask) {
    if (ask && window.showSaveFilePicker) {
      keepTarget(await window.showSaveFilePicker({ suggestedName: name, types: TYPES.slice(0, 1) }));
    }
    if (target && target.doc === status().doc) {
      const w = await target.file.createWritable();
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
      if (out?.action === "opened") keepTarget(file.handle);
    } else if (action === "save" || action === "save_as") {
      if (action === "save_as") target = null;
      const { doc } = status();
      const name = await keptName();
      // Projet quitté pendant la recherche du nom : rien à écrire.
      if (status().doc !== doc) return null;
      const bytes = write(name);
      // Copie gardée dans le navigateur ; un navigateur sans écriture dans son stockage privé
      // garde seulement le fichier du disque.
      if (await storage.put(name, bytes).catch(() => false)) await onstored();
      await toDisk(name, bytes, action === "save_as");
      return { path: name };
    } else if (action === "close") {
      backend().raw("web_close");
      target = null;
    }
    return null;
  }

  async function openStored(name) {
    await load(name, await storage.get(name));
  }

  return { run, openStored, load, drop };
}
