// Tâches longues des panneaux dans le navigateur (S24.15) : la commande tourne dans un worker
// sur une copie du projet, la page garde la main ; annuler arrête le worker. Une recherche au
// cadastre part de ce worker, seulement après une action de l'utilisateur (S14.2/REQ-04).

/**
 * @param app cœur WebAssembly (`file`, `takeFile`)
 * @param raw appel du cœur (`backend.raw`)
 * @param {(() => Worker) | null} openWorker ouvre un worker de calcul (`export.worker.js`)
 * @param module module WebAssembly compilé, partagé avec le worker
 * @param {() => void} changed prévient les panneaux quand la tâche a modifié le projet
 */
export function pageTasks(app, raw, { openWorker, module, changed = () => {} }) {
  /** Worker de la tâche en cours. */
  let worker = null;

  function stop() {
    worker?.terminate();
    worker = null;
  }

  function start(command, args) {
    const detached = raw("web_task_detach", { command, args });
    let w;
    const finish = (result) => {
      if (worker !== w) return;
      stop();
      if (raw("web_task_finish", result).applied) changed();
    };
    try {
      w = openWorker();
    } catch (e) {
      finish({ error: String(e?.message ?? e) });
      return raw("ui_task_status");
    }
    worker = w;
    w.onmessage = ({ data }) => {
      if (worker !== w) return;
      if ("percent" in data) raw("web_task_progress", data);
      else finish("error" in data ? { error: data.error } : { output: data.output });
    };
    w.onerror = (e) => finish({ error: e.message ?? "" });
    const files = [
      ...(detached.project ? [[detached.project, app.takeFile(detached.project)]] : []),
      ...detached.data.map((key) => [key, app.file(key)]),
    ].filter(([, bytes]) => bytes);
    w.postMessage(
      { kind: "task", module, files, task: detached.task, lang: raw("ui_state").lang, prefs: raw("web_preferences") },
      files.map(([, bytes]) => bytes.buffer),
    );
    return detached.status;
  }

  function cancel() {
    stop();
    raw("ui_task_cancel");
  }

  return { start, cancel };
}
