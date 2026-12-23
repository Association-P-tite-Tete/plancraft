// Calcul d'un export hors du fil de la page (S14.22/REQ-11). Le worker ouvre une seconde
// instance du cœur sur une copie du projet, publie la progression, puis rend le fichier écrit.
// Il ne reçoit rien pendant le calcul : la page annule en l'arrêtant. Aucune requête réseau, le
// module WebAssembly est celui déjà compilé par la page.
import init, { PlanCraft } from "../pkg/plancraft_web.js";

self.onmessage = async ({ data }) => {
  try {
    await init({ module_or_path: data.module });
    const app = new PlanCraft(data.lang);
    for (const [path, bytes] of data.files) app.putFile(path, bytes);
    if (data.prefs) app.call("web_load_preferences", JSON.stringify({ json: data.prefs }));
    const output = JSON.parse(
      app.exportRun(JSON.stringify(data.task), (percent, message) => self.postMessage({ percent, message })),
    );
    const bytes = app.takeFile(data.path) ?? null;
    self.postMessage({ output, bytes }, bytes ? [bytes.buffer] : []);
  } catch (e) {
    // Erreur de la commande : `{ code, message, path }` ; sinon arrêt du cœur, son texte.
    const error = e?.code ? { code: e.code, message: e.message, path: e.path ?? null } : String(e?.message ?? e);
    self.postMessage({ error });
  }
};
