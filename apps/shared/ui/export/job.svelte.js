// Travail en cours d'une fenêtre Imprimer ou Exporter (S24.16) : avancement, fin et erreur, lus
// chez `exporter` (bureau ou navigateur).

/** Période de lecture de l'avancement d'un export long, en millisecondes. */
const POLL_MS = 150;

const text = (e) => e?.message ?? String(e);

export function createJob(exporter, t) {
  let status = $state(null);
  let error = $state(null);
  let notice = $state(null);
  /** Fichier écrit par le dernier export. */
  let written = $state(null);
  let timer = null;

  function reset() {
    error = null;
    notice = null;
    written = null;
  }

  function follow(s) {
    status = s;
    clearTimeout(timer);
    if (!s) return;
    if (s.state === "running") {
      timer = setTimeout(async () => follow(await exporter.status()), POLL_MS);
    } else if (s.state === "done") {
      written = s.path || null;
    } else if (s.state === "cancelled") {
      notice = t("export-dialog-cancelled");
    } else if (s.state === "failed") {
      // REQ-08 : message traduit, réglages gardés tels que saisis.
      error = s.error?.message ?? s.error?.code ?? "";
    }
  }

  return {
    get status() { return status; },
    get running() { return status?.state === "running"; },
    get error() { return error; },
    get notice() { return notice; },
    get written() { return written; },
    reset,
    fail: (e) => (error = text(e)),
    async start(request) {
      reset();
      try {
        follow(await exporter.start(request));
      } catch (e) {
        error = text(e);
      }
    },
    async cancel() {
      await exporter.cancel();
      follow(await exporter.status());
    },
    stop: () => clearTimeout(timer),
  };
}
