// Démarrage de l'application navigateur (S14.2) : cœur WebAssembly, rendu du canevas (WebGPU,
// sinon WebGL2), panneaux du bureau branchés sur le cœur, service worker pour relancer sans
// réseau. Après le chargement, aucune requête sans action de l'utilisateur :
// seuls la recherche au cadastre et l'import d'une parcelle (panneau Terrain) en font (REQ-04, S24.15).
import "virtual:plancraft-tokens.css";
import { mount, tick } from "svelte";
import init, { PlanCraft, openRenderer } from "../pkg/plancraft_web.js";
import wasmUrl from "../pkg/plancraft_web_bg.wasm?url";
import { setBackend } from "../../desktop/ui/src/lib/api.js";
import { translator } from "../../desktop/ui/src/lib/i18n.js";
import { webBackend } from "./backend.js";
import { pagePrinter } from "./print.js";
import { pageTasks } from "./tasks.js";
import { pageFiles } from "./files.js";
import * as storage from "./storage.js";
import * as prefsStore from "./prefs.js";
import Shell from "./Shell.svelte";
import tokens from "../../../design/tokens.json";

/** Cœur compilé une fois, partagé avec le worker d'export (S14.22/REQ-11). */
async function compile(url) {
  try {
    return await WebAssembly.compileStreaming(fetch(url));
  } catch {
    // Serveur sans le type `application/wasm`.
    return WebAssembly.compile(await (await fetch(url)).arrayBuffer());
  }
}

async function start() {
  const module = await compile(wasmUrl);
  await init({ module_or_path: module });
  const app = new PlanCraft(navigator.language || "fr");
  let shell;
  let frame = 0;
  // Images présentées : les essais attendent qu'il augmente plutôt qu'un délai fixe (S26.3).
  let frames = 0;
  const redraw = () => {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      try {
        shell?.drawOverlay(JSON.parse(app.present()));
      } catch (e) {
        // Image non présentée : signalée, sinon un canevas resté sur l'image précédente passe inaperçu.
        console.warn("plancraft: present", e);
        shell?.drawOverlay(null);
      }
      document.documentElement.dataset.frame = String(++frames);
    });
  };
  const props = $state({
    backend: null,
    strings: {},
    lang: undefined,
    gpu: null,
    files: null,
    keep: null,
    rescue: null,
    projects: [],
    onopenstored: null,
    onremovestored: null,
    ondropfiles: null,
    leave: null,
    dialog: null,
    status: null,
    proposal: null,
  });
  // Projets gardés dans le navigateur : la liste sert aussi aux récents (S25.1/REQ-13).
  const stored = async () => {
    props.projects = await storage.list().catch(() => []);
    props.backend?.raw("web_stored", { names: props.projects });
    // Récents gardés dès l'enregistrement, sans attendre le rafraîchissement de la page.
    if (props.backend) prefsStore.saveRecent(props.backend.raw("web_recent"));
  };
  // Le projet affiché va être quitté : question s'il a des modifications non enregistrées.
  props.leave = () => {
    const { modified, project } = props.backend.raw("ui_state").status;
    return !modified || confirm(translator(props.strings)("keymap-browser-unsaved", { name: project ?? "" }));
  };
  // Onglet fermé ou rechargé : la question est celle du navigateur, son texte ne se choisit pas.
  window.addEventListener("beforeunload", (e) => {
    if (props.backend?.raw("ui_state").status.modified) e.preventDefault();
  });
  const files = pageFiles(app, () => props.backend, storage, stored, props.leave, (name) => {
    props.backend.changed();
    shell?.storedGone(name);
  });
  const raw = (name, args) => props.backend.raw(name, args);
  const openWorker = () => new Worker(new URL("./export.worker.js", import.meta.url), { type: "module" });
  const printer = pagePrinter(app, raw, { module, openWorker });
  const tasks = pageTasks(app, raw, { module, openWorker, changed: () => props.backend.changed() });
  props.backend = webBackend(app, {
    redraw,
    file: files.run,
    openRecent: (path) => files.openStored(path.replace(/^\//, "")),
    // Sans projet (écran d'accueil), rien à exporter ni à imprimer, comme au bureau.
    dialog(name) {
      // Export en cours : sa fenêtre et sa progression restent à l'écran.
      if (name && props.dialog && props.backend.raw("ui_export_status").state === "running") return;
      props.dialog = name === "about" || props.backend.raw("ui_state").status.project ? name : null;
    },
    exportFile: printer.exportFile,
    cancelExport: printer.cancelExport,
    exportStatus: printer.exportStatus,
    print: printer.print,
    download: printer.downloadFile,
    startTask: tasks.start,
    cancelTask: tasks.cancel,
  });
  // Boutons de fichiers de la page : les panneaux relisent l'état une fois le projet ouvert
  // (nom du projet, niveaux), comme après un projet gardé dans le navigateur.
  props.files = (action) =>
    files.run(action).then((out) => {
      props.backend.changed();
      return out;
    });
  props.keep = files.keep;
  props.rescue = {
    list: files.rescues,
    discard: files.discard,
    resume: (file) =>
      files.resume(file).then((found) => {
        if (found) props.backend.changed();
        return found;
      }),
  };
  props.onopenstored = (name) => files.openStored(name).then(() => props.backend.changed());
  props.onremovestored = (name) => files.removeStored(name).then(() => props.backend.changed());
  // S25.9/REQ-07, REQ-10 : fichiers déposés, un `file.open_any` chacun.
  props.ondropfiles = (list) =>
    files.drop(list).then((results) => {
      props.backend.changed();
      return results;
    });
  setBackend(props.backend);
  // Préférences gardées dans le stockage local du navigateur (S25.2/REQ-12), relues avant le
  // premier affichage (REQ-04).
  const saved = prefsStore.load();
  if (saved) props.backend.raw("web_load_preferences", { json: saved });
  const recent = prefsStore.loadRecent();
  if (recent) props.backend.raw("web_load_recent", { entries: recent });
  const first = props.backend.raw("ui_state");
  props.strings = first.strings;
  props.lang = first.lang;
  props.status = first.status;
  props.proposal = first.proposal?.proposal?.id ?? null;
  // Langue changée à chaud (S22.2/REQ-02) : textes de la page repris après chaque changement.
  props.backend.listen("refresh", () => {
    const state = props.backend.raw("ui_state");
    props.strings = state.strings;
    props.lang = state.lang;
    props.status = state.status;
    props.proposal = state.proposal?.proposal?.id ?? null;
    prefsStore.save(props.backend.raw("web_preferences"));
    prefsStore.saveRecent(props.backend.raw("web_recent"));
  });
  await stored();

  shell = mount(Shell, { target: document.getElementById("app"), props });
  await tick();
  try {
    const renderer = await openRenderer(shell.canvasElement());
    props.gpu = renderer.backend;
    app.attach(renderer);
  } catch (e) {
    // REQ-09 : ni WebGPU ni WebGL2 ; la page le dit, les panneaux restent utilisables.
    console.warn(String(e));
    props.gpu = null;
  }
  document.documentElement.dataset.gpu = props.gpu ?? "none";
  // Sans projet ouvert, l'écran d'accueil remplace la vue (S25.1/REQ-01), comme au bureau.
  // Accès des essais (Playwright) et de la console : le document affiché.
  const doc = () => JSON.parse(app.call("web_document", "{}"));
  window.plancraft = { app, backend: props.backend, storage, rescues: files.rescues, doc };
  // Polices chargées dès le départ : un panneau monté plus tard (S24.2, import paresseux) ne
  // déclenche plus de requête après le chargement (REQ-04) et elles restent en cache (REQ-08).
  await Promise.all(
    Object.values(tokens.font).map((f) => document.fonts?.load(`12px "${f.family}"`).catch(() => null)),
  );
  document.documentElement.dataset.ready = "true";
}

start().then(() => {
  // REQ-08 : fichiers de l'application gardés pour relancer sans réseau (une fois la page prête,
  // pour ne pas ralentir le premier chargement).
  if ("serviceWorker" in navigator && import.meta.env.PROD) {
    navigator.serviceWorker.register("./sw.js").catch((e) => console.warn(String(e)));
  }
});
