<script>
  // Panneau Désordres (S24.19) : désordres du projet avec gravité, pièce et nombre de photos
  // (REQ-09), cadrage au clic (REQ-10), photos déposées (REQ-08, REQ-12) et rapport de visite
  // (REQ-11). Tout passe par le registre (`defect.*`, `asset.add`, `visit.report`).
  import { onDestroy } from "svelte";
  import { api, exporter } from "../../../../desktop/ui/src/lib/api.js";
  import { PLAN_VIEW } from "../../rooms/rooms.js";
  import { PHOTO_TYPES, VISIT_REPORT, sorted, photoType, photoPath, base64 } from "./defects.js";

  let { state: app, t, run } = $props();

  /** Période de lecture de l'avancement du rapport, en millisecondes. */
  const POLL_MS = 150;

  let defects = $state([]);
  let selected = $state([]);
  let order = $state(null);
  let over = $state(null);
  let error = $state(null);
  let report = $state(null);
  let timer = null;

  let shown = $derived(sorted(defects, order));
  let stamp = $derived(`${app?.status?.project ?? ""}|${app?.status?.history_len ?? 0}|${app?.status?.history_applied ?? 0}`);
  let running = $derived(report?.state === "running");

  async function load(project) {
    if (!project) {
      defects = [];
      return;
    }
    try {
      defects = (await api.call("defect.list", {}))?.defects ?? [];
    } catch (e) {
      defects = [];
      error = e?.message ?? String(e);
    }
  }

  $effect(() => {
    stamp;
    load(app?.status?.project);
  });

  // La sélection change aussi dans la vue : relue à chaque état reçu.
  async function readSelection(project) {
    try {
      selected = project ? ((await api.call("selection.get", {}))?.object_ids ?? []) : [];
    } catch {
      selected = [];
    }
  }
  $effect(() => {
    app;
    readSelection(app?.status?.project);
  });

  const nextOrder = () => (order = { null: "desc", desc: "asc", asc: null }[order]);

  // REQ-10 : niveau du désordre, sélection, puis cadrage sur son repère.
  function goTo(d) {
    return run(
      (async () => {
        if (d.level_id !== app.status.level_id) await api.setLevel(d.level_id);
        await api.call("selection.set", { object_ids: [d.defect_id] });
        await api.call("view.fit", { view_id: PLAN_VIEW, object_ids: [d.defect_id] });
      })(),
    );
  }

  const refuse = () => (error = t("defect-photo-invalid"));

  /** Images lues par la page (navigateur, bouton Ajouter une photo) : rien n'est ajouté si l'une
   *  n'est ni PNG ni JPEG (REQ-12). */
  async function addFiles(d, files) {
    error = null;
    const photos = [];
    for (const file of files) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const media_type = photoType(bytes);
      if (!media_type) return refuse();
      photos.push({ media_type, base64: base64(bytes), name: file.name });
    }
    if (!photos.length) return;
    await run(
      (async () => {
        const asset_ids = [];
        for (const photo of photos) asset_ids.push((await api.call("asset.add", photo)).asset_id);
        await api.call("defect.update", { defect_id: d.defect_id, asset_ids });
      })(),
    );
  }

  /** Fichiers déposés dans le bureau : la commande les lit et vérifie leur contenu. */
  async function addPaths(d, paths) {
    error = null;
    if (!paths.every(photoPath)) return refuse();
    try {
      await api.call("defect.update", { defect_id: d.defect_id, add_photos: paths });
    } catch (e) {
      error = e?.code === "unsupported_image" ? t("defect-photo-invalid") : (e?.message ?? String(e));
    }
  }

  const hasFiles = (e) => [...(e.dataTransfer?.types ?? [])].includes("Files");
  function dragover(e, d) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    over = d.defect_id;
  }
  function drop(e, d) {
    if (!hasFiles(e)) return;
    // Pris ici : la page n'importe pas l'image dans le plan.
    e.preventDefault();
    over = null;
    addFiles(d, [...e.dataTransfer.files]);
  }

  const remove = (d) => run(api.call("defect.delete", { defect_id: d.defect_id }));

  function follow(s) {
    clearTimeout(timer);
    report = s;
    if (s?.state === "running") timer = setTimeout(async () => follow(await exporter.status()), POLL_MS);
    else if (s?.state === "failed") error = s.error?.message ?? s.error?.code ?? "";
  }

  // REQ-11 : la coquille demande où enregistrer, puis `visit.report` écrit le PDF.
  async function visit() {
    error = null;
    report = null;
    try {
      follow(await exporter.start({ format: VISIT_REPORT, options: {} }));
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
  async function cancel() {
    await exporter.cancel();
    follow(await exporter.status());
  }
  onDestroy(() => clearTimeout(timer));
</script>

<section class="defects" aria-label={t("panel-defects-name")} data-defects-panel>
  <div class="actions">
    <button type="button" data-defect-sort={order ?? "number"} disabled={!defects.length} onclick={nextOrder}>
      {t(`defect-panel-sort-${order ?? "number"}`)}
    </button>
    <button type="button" data-defect-report disabled={!defects.length || running} onclick={visit}>{t("defect-panel-report")}</button>
  </div>
  {#if error}<p class="error" role="alert" data-defect-error>{error}</p>{/if}
  {#if running}
    <p class="report" role="status" data-defect-report-state="running">
      <progress max="100" value={report.percent ?? 0} aria-label={t("defect-panel-report")}></progress>
      {#if report.cancellable}<button type="button" data-defect-report-cancel onclick={cancel}>{t("export-dialog-cancel")}</button>{/if}
    </p>
  {:else if report?.state === "done"}
    <p class="report" role="status" data-defect-report-state="done">{t("export-dialog-done", { path: report.path ?? "" })}</p>
  {/if}
  {#if !defects.length}
    <p class="empty">{t("defect-panel-empty")}</p>
  {:else}
    <p class="empty">{t("defect-panel-drop-hint")}</p>
  {/if}
  <ul class="list">
    {#each shown as d (d.defect_id)}
      <li
        data-defect-row={d.defect_id}
        class:over={over === d.defect_id}
        ondragover={(e) => dragover(e, d)}
        ondragleave={() => (over = null)}
        ondrop={(e) => drop(e, d)}
        ondefectphotos={(e) => addPaths(d, e.detail.paths)}
      >
        <button type="button" class="go" data-defect-go={d.defect_id} aria-pressed={selected.includes(d.defect_id)} onclick={() => goTo(d)}>
          <span class="severity" data-severity={d.severity}>{t(`defect-severity-${d.severity}`)}</span>
          <span class="name">{t("defect-panel-row", { number: d.number, kind: d.kind_label })}</span>
          <span class="meta">
            <span data-defect-room>{d.room_name ?? t("defect-panel-no-room")}</span>
            · <span data-defect-photos title={d.photos.map((p) => p.name).filter(Boolean).join(", ")}>{t("defect-panel-photos", { count: d.photos.length })}</span>
          </span>
          {#if d.comment}<span class="meta">{d.comment}</span>{/if}
        </button>
        <label class="photo">
          <span aria-hidden="true">+</span>
          <input
            type="file"
            multiple
            accept={PHOTO_TYPES.join(",")}
            data-defect-photo={d.defect_id}
            aria-label={t("defect-panel-add-photo", { number: d.number })}
            onchange={(e) => {
              const files = [...e.currentTarget.files];
              e.currentTarget.value = "";
              addFiles(d, files);
            }}
          />
        </label>
        <button type="button" class="delete" data-defect-delete={d.defect_id} aria-label={t("defect-panel-delete", { number: d.number })} onclick={() => remove(d)}>×</button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .defects { display: flex; flex-direction: column; gap: 4px; padding: 4px 8px 8px; }
  .actions { display: flex; gap: 4px; flex-wrap: wrap; }
  .list { list-style: none; margin: 0; padding: 0; }
  .list li { display: flex; align-items: stretch; gap: 2px; border: 1px solid transparent; }
  .list li.over { border-color: var(--accent); }
  .go { flex: 1; display: flex; flex-wrap: wrap; align-items: center; gap: 2px 6px; text-align: left; border: none; background: none; padding: 4px; min-width: 0; }
  .go[aria-pressed="true"] { background: var(--surface-pressed); }
  .severity { font-size: 0.846rem; padding: 0 6px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface-pressed); color: var(--ink); }
  .severity[data-severity="2"] { border-color: var(--warn); }
  .severity[data-severity="3"] { border-color: var(--warn); background: var(--warn); color: #fff; }
  .meta { color: var(--muted); font-size: 0.923rem; flex-basis: 100%; }
  .photo, .delete { min-width: 24px; min-height: 24px; display: inline-flex; align-items: center; justify-content: center; border: none; background: none; }
  .photo { position: relative; }
  .photo input { position: absolute; inset: 0; opacity: 0; width: 100%; cursor: pointer; }
  .photo:focus-within { outline: 2px solid var(--accent); }
  .error { color: var(--warn); margin: 2px 0; }
  .report { display: flex; gap: 6px; align-items: center; margin: 2px 0; }
  .empty { color: var(--muted); margin: 2px 0; }
</style>
