// Fichiers de l'application navigateur (S14.2/REQ-03, REQ-04) : ouvrir depuis le disque,
// enregistrer sur le disque (sélecteur de fichier du navigateur, sinon téléchargement) et
// garder chaque projet enregistré dans le navigateur. Le cœur lit et écrit en mémoire ; rien
// ne part vers un serveur.
const EXT = ".plancraft";
/** Fichiers à importer (S25.9) : formats lus par le registre, reconnus ensuite par le contenu. */
const IMPORTS = [".dxf", ".dwg", ".pdf", ".png", ".jpg", ".jpeg", ".tif", ".tiff", ".webp", ".gltf", ".glb", ".obj", ".bcf"];
const TYPES = [
  { description: "PlanCraft", accept: { "application/octet-stream": [EXT] } },
  { description: "Plans, images, modèles 3D, remarques", accept: { "application/octet-stream": IMPORTS } },
];

/** Nom d'un projet rangé sous une autre extension : `projet.zip` devient `projet.plancraft`. */
function projectName(name) {
  return name.toLowerCase().endsWith(EXT) ? name : `${name.replace(/(?<=.)\.[a-z][a-z0-9]{0,4}$/i, "")}${EXT}`;
}

/**
 * @param app cœur WebAssembly (`putFile`, `file`, `takeFile`)
 * @param backend fonction rendant le pont des panneaux (`raw`)
 * @param storage stockage du navigateur (storage.js)
 * @param onstored appelé quand la liste des projets gardés change
 * @param leave rend `false` si l'utilisateur garde le projet affiché, modifié et non enregistré
 * @param ongone appelé avec le nom du projet affiché quand un autre onglet vient de le supprimer
 */
export function pageFiles(app, backend, storage, onstored = () => {}, leave = () => true, ongone = () => {}) {
  /** Fichier du disque où enregistrer (sélecteur de fichier) et le document qu'il contient : un
   *  autre projet, créé ou ouvert ensuite, ne doit jamais l'écraser. */
  let target = null;
  /** Copie gardée dans le navigateur : son nom et le document qu'elle contient. */
  let kept = null;
  /** Projet ouvert depuis un fichier : le document et la date d'enregistrement de ce fichier. */
  let opened = null;
  /** Champ de choix de fichier en cours. */
  let picker = null;

  const status = () => backend().raw("ui_state").status;

  /** Format et projet d'un fichier, sans l'ouvrir ; un projet illisible lève l'erreur d'ouverture. */
  function probe(name, bytes) {
    // Sans barre : jamais un fichier déjà ouvert, et le message d'erreur cite le nom choisi.
    const path = name;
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
   * l'occupe déjà. Deux « Nouveau projet » gardent ainsi chacun la leur. Une copie du même projet,
   * enregistrée après le fichier ouvert, garde aussi sa place.
   */
  async function keptName() {
    const { doc } = status();
    if (kept?.doc === doc) return kept.name;
    const wanted = diskName();
    const id = backend().raw("web_project_id");
    const names = new Set(await storage.list().catch(() => []));
    let name = wanted;
    for (let n = 2; names.has(name) && !(await holds(name, id)); n += 1) {
      name = `${wanted.slice(0, -EXT.length)} (${n})${EXT}`;
    }
    kept = { doc, name };
    return name;
  }

  /** Nom de fichier du projet affiché : celui de son fichier, sinon le nom du projet. */
  function diskName() {
    const { path, project } = status();
    return storage.fileName(path ? path.split("/").pop() : project);
  }

  /** La copie `name` est-elle celle du projet `project`, dans la version ouverte ou plus ancienne ? */
  async function holds(name, project) {
    try {
      const copy = probe(name, await storage.get(name));
      return copy.project === project && opened?.doc === status().doc && copy.saved_at <= opened.savedAt;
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
    // Le contenu décide, pas l'extension : un projet renommé demande aussi avant de remplacer
    // celui qui est affiché, et reprend son extension.
    const { format, project, saved_at: savedAt } = probe(name, bytes);
    const isProject = format === "plancraft" && project;
    const path = `/${isProject ? projectName(name) : name}`;
    if (isProject) {
      if (!leave()) return null;
      // Autre fichier du même nom : sans fermer d'abord, le cœur garderait le projet affiché.
      if (status().path === path) backend().raw("web_close");
    }
    app.putFile(path, bytes);
    const out = backend().raw("web_open_any", { path });
    if (out.action === "opened") opened = { doc: status().doc, savedAt };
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
      return window.showOpenFilePicker({ types: TYPES }).then(
        async ([h]) => {
          const file = await h.getFile();
          file.handle = h;
          return file;
        },
        (e) => {
          // Choix annulé : rien à ouvrir.
          if (e?.name === "AbortError") return null;
          throw e;
        },
      );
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

  /** Fichier du disque choisi par l'utilisateur ; `null` s'il annule. */
  async function pickSave() {
    try {
      return await window.showSaveFilePicker({ suggestedName: diskName(), types: TYPES.slice(0, 1) });
    } catch (e) {
      if (e?.name === "AbortError") return null;
      throw e;
    }
  }

  async function writeDisk(file, bytes) {
    const w = await file.createWritable();
    await w.write(bytes);
    await w.close();
  }

  function download(name, bytes) {
    const url = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  /**
   * Enregistre le projet : choisir le fichier, écrire, et seulement ensuite retenir ce fichier et
   * marquer le projet enregistré. Un choix annulé ou une écriture refusée ne changent donc rien.
   * Rend `null` si rien n'est enregistré ; une écriture refusée lève l'erreur.
   */
  async function save(ask) {
    const { doc } = status();
    let file = target?.doc === doc ? target.file : null;
    if (ask) {
      file = window.showSaveFilePicker ? await pickSave() : null;
      if (!file && window.showSaveFilePicker) return null;
    }
    const name = await keptName();
    // Projet quitté pendant le choix du fichier ou la recherche du nom : rien à écrire.
    if (status().doc !== doc) return null;
    const path = `/${name}`;
    const { revision } = backend().raw("web_save_copy", { path });
    const bytes = app.file(path);
    // Copie gardée dans le navigateur ; un navigateur sans écriture dans son stockage privé
    // garde seulement le fichier du disque.
    const stored = await storage.put(name, bytes).catch(() => false);
    if (stored) await onstored();
    // Gardé nulle part : le sélecteur de fichier, sinon un téléchargement.
    if (!file && !stored && !ask && window.showSaveFilePicker) {
      try {
        file = await pickSave();
        if (!file) return null;
      } catch {
        // Sélecteur refusé (clic trop ancien) : téléchargement.
      }
    }
    if (file) await writeDisk(file, bytes);
    else if (ask || !stored) download(name, bytes);
    if (file || ask) target = file && { file, doc };
    // Une modification faite pendant l'écriture reste à enregistrer.
    backend().raw("web_saved", { doc, path, revision });
    await saved(doc);
    return { path: name };
  }

  async function run(action) {
    if (action === "open") {
      const file = await pickFile();
      if (!file) return null;
      const out = await load(file.name, new Uint8Array(await file.arrayBuffer()));
      // Fichier du disque gardé pour « Enregistrer » seulement quand c'est le projet ouvert :
      // un plan importé ne doit jamais être écrasé.
      if (out?.action === "opened") target = file.handle ? { file: file.handle, doc: status().doc } : null;
    } else if (action === "save" || action === "save_as") {
      return save(action === "save_as");
    } else if (action === "close") {
      backend().raw("web_close");
      target = null;
    }
    return null;
  }

  // Copies de secours (S14.19) : un fichier « <identifiant> <nom du projet> » par projet ouvert dans
  // cet onglet, hors des projets enregistrés. Tant que l'onglet vit, un verrou du navigateur porte
  // ce nom : un autre onglet ne propose pas de reprendre un travail en cours ici.
  /** Copie de l'onglet : `{ doc, file, release }`. */
  let rescue = null;
  /** Écritures l'une après l'autre : la dernière est la plus récente. */
  let copying = Promise.resolve();
  const queue = (work) => (copying = copying.then(work, work));

  /** Retient `file` comme copie du document `doc` ; `false` si un autre onglet l'a déjà. */
  async function hold(doc, file) {
    let release = () => {};
    if (navigator.locks) {
      const mine = await new Promise((settled) => {
        navigator.locks
          .request(file, { ifAvailable: true }, (lock) => {
            settled(Boolean(lock));
            return lock && new Promise((done) => (release = done));
          })
          .catch(() => settled(false));
      });
      if (!mine) return false;
    }
    rescue?.release();
    rescue = { doc, file, release };
    return true;
  }

  /**
   * Garde le projet affiché dans sa copie de secours : ni le projet enregistré, ni son fichier sur le
   * disque, ni sa marque « modifié » ne changent. Rend `false` si le navigateur ne peut pas le garder.
   */
  function keep() {
    return queue(async () => {
      const { doc } = status();
      if (!doc) return true;
      if (rescue?.doc !== doc) await hold(doc, `${crypto.randomUUID()} ${diskName()}`);
      if (status().doc !== doc) return true;
      const path = `/${storage.RESCUE}/${rescue.file}`;
      backend().raw("web_copy", { path });
      return storage.put(rescue.file, app.takeFile(path), storage.RESCUE);
    }).catch(() => false);
  }

  /** Projet enregistré : sa copie de secours ne sert plus, sauf s'il a changé depuis. */
  const saved = (doc) =>
    queue(async () => {
      if (rescue?.doc !== doc || status().modified) return;
      await storage.remove(rescue.file, storage.RESCUE);
      rescue.release();
      rescue = null;
    }).catch(() => {});

  /** Copies déjà cherchées depuis l'ouverture de la page. */
  let looked = false;
  const heldLocks = async () => new Set(((await navigator.locks?.query())?.held ?? []).map((l) => l.name));

  /** Copies à reprendre, la plus récente d'abord : `{ file, name, at, survey }`, `survey` si un relevé
   *  y est en cours. Celles des autres onglets ouverts n'y sont pas. */
  async function rescues() {
    await copying.catch(() => {});
    if (rescue && rescue.doc !== status().doc) {
      rescue.release();
      rescue = null;
      // Le verrou se libère au tour suivant.
      await new Promise((r) => setTimeout(r));
    }
    const files = await storage.list(storage.RESCUE).catch(() => []);
    // Page rechargée : le navigateur ne rend pas tout de suite les verrous de la page d'avant.
    let held = await heldLocks();
    for (let i = 0; i < 8 && !looked && files.some((f) => held.has(f)); i++) {
      await new Promise((r) => setTimeout(r, 100));
      held = await heldLocks();
    }
    looked = true;
    const out = [];
    for (const file of files) {
      if (held.has(file)) continue;
      try {
        const bytes = await storage.get(file, storage.RESCUE);
        // Écriture coupée avant d'aboutir : rien à reprendre.
        if (!bytes.length) continue;
        const at = await storage.changedAt(file, storage.RESCUE);
        out.push({ file, name: rescuedName(file).slice(0, -EXT.length), at, survey: hasSurvey(file, bytes) });
      } catch {
        // Retirée entre-temps par un autre onglet.
      }
    }
    return out.sort((a, b) => b.at - a.at);
  }

  const rescuedName = (file) => file.slice(file.indexOf(" ") + 1);

  /** Un relevé est-il en cours dans la copie ? Illisible : proposée quand même, l'ouvrir dira pourquoi. */
  function hasSurvey(file, bytes) {
    try {
      return Boolean(probe(file, bytes).survey);
    } catch {
      return false;
    }
  }

  /** Rouvre une copie de secours, encore à enregistrer. Un projet enregistré depuis dans un autre
   *  onglet garde sa place : « Enregistrer » écrit alors à côté. Rend `false` si un autre onglet a
   *  repris ou supprimé la copie. */
  function resume(file) {
    return queue(async () => {
      if (!(await hold(null, file))) return false;
      try {
        const bytes = await storage.get(file, storage.RESCUE);
        const name = rescuedName(file);
        const { saved_at: savedAt } = probe(name, bytes);
        const path = `/${name}`;
        app.putFile(path, bytes);
        backend().raw("web_resume", { path });
        const { doc } = status();
        opened = { doc, savedAt };
        kept = null;
        rescue.doc = doc;
        backend().raw("ui_action", { name: "fit" });
        return true;
      } catch (e) {
        rescue.release();
        rescue = null;
        if (e?.name === "NotFoundError") return false;
        throw e;
      }
    });
  }

  /** Efface une copie de secours ; `false` si un autre onglet l'a reprise depuis. */
  async function discard(file) {
    const erase = async () => {
      await storage.remove(file, storage.RESCUE);
      return true;
    };
    if (!navigator.locks) return erase();
    return navigator.locks.request(file, { ifAvailable: true }, (lock) => (lock ? erase() : false));
  }

  async function openStored(name) {
    await load(name, await storage.get(name));
  }

  /** Supprime un projet gardé dans le navigateur. Affiché ici sans fichier sur le disque, il reste
   *  ouvert et redevient à enregistrer. */
  async function removeStored(name) {
    await storage.remove(name);
    lost(name);
    tabs?.postMessage({ removed: name });
    await onstored();
  }

  /** La copie `name` n'est plus dans le navigateur : si c'est le projet affiché, il est à enregistrer. */
  function lost(name) {
    const { doc, path } = status();
    if (path !== `/${name}` || target?.doc === doc) return false;
    backend().raw("web_touch");
    return true;
  }

  // Les autres onglets de l'application : un projet supprimé dans l'un peut être affiché dans l'autre.
  const tabs = globalThis.BroadcastChannel ? new BroadcastChannel("plancraft-stored") : null;
  tabs?.addEventListener("message", async ({ data }) => {
    if (lost(data.removed)) ongone(data.removed);
    await onstored();
  });

  return { run, openStored, removeStored, load, drop, keep, rescues, resume, discard };
}
