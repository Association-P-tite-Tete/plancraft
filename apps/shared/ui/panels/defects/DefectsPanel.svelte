<script>
  // Panneau Désordres (S24.19) : désordres du projet avec gravité, pièce, nombre et vignettes
  // des photos (REQ-09), cadrage au clic (REQ-10), photos déposées (REQ-08, REQ-12) et rapport de visite
  // (REQ-11). Tout passe par le registre (`defect.*`, `visit.report`).
  import { onDestroy } from "svelte";
  import WrittenFile from "../../export/WrittenFile.svelte";
  import { api, exporter } from "../../../../desktop/ui/src/lib/api.js";
  import { PLAN_VIEW } from "../../rooms/rooms.js";
  import { PHOTO_TYPES, VISIT_REPORT, SHOWN_PHOTOS, sorted, photoType, photoPath, base64, thumbnails } from "./defects.js";

  let { state: app, t, run } = $props();

  /** Période de lecture de l'avancement du rapport, en millisecondes. */
  const POLL_MS = 150;

  let defects = $state([]);
  let selected = $state([]);
  let order = $state(null);
  let over = $state(null);
  let error = $state(null);
  /** Photos ajoutées dont la position demandée n'a pas pu être gardée. */
  let noGps = $state(0);
  // À part : la lecture suivante l'efface dès qu'elle réussit.
  let listError = $state(null);
  let report = $state(null);
  /** La position des photos est retirée à l'ajout, sauf si l'utilisateur la garde. */
  let keepGps = $state(false);
  const gps = () => (keepGps ? { keep_gps: true } : {});
  let timer = null;
  let gone = false;

  // Identité du projet affiché, et non son nom : deux projets peuvent porter le même.
  let doc = $derived(app?.status?.doc ?? null);
  let shown = $derived(sorted(defects, order));
  let stamp = $derived(`${doc}|${app?.status?.history_len ?? 0}|${app?.status?.history_applied ?? 0}`);
  let running = $derived(report?.state === "running");

  // Rien ne passe d'un projet à l'autre : ni message, ni rapport suivi, ni liste.
  $effect(() => {
    doc;
    clearTimeout(timer);
    defects = [];
    selected = [];
    over = null;
    error = null;
    noGps = 0;
    listError = null;
    report = null;
    keepGps = false;
    images = {};
  });

  // Une réponse arrivée après une demande plus récente est ignorée.
  let reads = 0;
  async function load(asked) {
    const turn = ++reads;
    if (!asked) return;
    try {
      const found = (await api.call("defect.list", { doc: asked }))?.defects ?? [];
      if (turn !== reads) return;
      defects = found;
      listError = null;
    } catch (e) {
      if (turn !== reads) return;
      defects = [];
      listError = e?.message ?? String(e);
    }
  }

  $effect(() => {
    stamp;
    load(doc);
  });

  // La sélection change aussi dans la vue : relue quand son empreinte change.
  let selection = $derived(app?.selection_key);
  let selections = 0;
  async function readSelection(asked) {
    const turn = ++selections;
    let ids = [];
    try {
      if (asked) ids = (await api.call("selection.get", { doc: asked }))?.object_ids ?? [];
    } catch {
      ids = [];
    }
    if (turn === selections) selected = ids;
  }
  $effect(() => {
    selection;
    readSelection(doc);
  });

  // Vignettes des photos montrées, par ressource : `null`, image illisible.
  const thumbs = thumbnails(api.call);
  let images = $state({});
  $effect(() => {
    const asked = doc;
    for (const id of new Set(defects.flatMap((d) => d.photos.slice(0, SHOWN_PHOTOS).map((p) => p.asset_id)))) {
      thumbs.read(asked, id).then((src) => {
        if (!gone && doc === asked) images[id] = src;
      });
    }
  });

  /** Nom d'une photo ; une photo ajoutée sans nom a un texte de repli. */
  const photoName = (p) => p.name || t("defect-panel-photo");

  const nextOrder = () => (order = { null: "desc", desc: "asc", asc: null }[order]);

  // REQ-10 : niveau du désordre, sélection, puis cadrage sur son repère.
  function goTo(d) {
    return run(
      (async () => {
        if (app.levels?.roof?.shown || d.level_id !== app.status.level_id) await api.setLevel(d.level_id);
        await api.call("selection.set", { object_ids: [d.defect_id] });
        await api.call("view.fit", { view_id: PLAN_VIEW, object_ids: [d.defect_id] });
      })(),
    );
  }

  const refuse = () => (error = t("defect-photo-invalid"));

  /** Images lues par la page (navigateur, bouton Ajouter une photo) : rien n'est ajouté si l'une
   *  n'est ni PNG ni JPEG (REQ-12), ou si le projet a changé pendant la lecture. */
  async function addFiles(d, files) {
    const target = doc;
    error = null;
    const photos = [];
    for (const file of files) {
      let bytes;
      try {
        bytes = new Uint8Array(await file.arrayBuffer());
      } catch {
        // Dossier déposé, ou fichier disparu : illisible, donc pas une image.
        bytes = new Uint8Array();
      }
      if (doc !== target) return;
      if (!photoType(bytes)) return refuse();
      photos.push(base64(bytes));
    }
    if (!photos.length) return;
    await run(attach(target, () => api.call("defect.update", { doc: target, defect_id: d.defect_id, add_photos_base64: photos, ...gps() })));
  }

  /** Fichiers déposés dans le bureau : la commande les lit et vérifie leur contenu. */
  async function addPaths(d, paths) {
    const target = doc;
    error = null;
    if (!paths.every(photoPath)) return refuse();
    await run(attach(target, () => api.call("defect.update", { doc: target, defect_id: d.defect_id, add_photos: paths, ...gps() })));
  }

  /** Ajout dans le projet `target` ; son échec ne s'affiche que s'il est encore ouvert. */
  async function attach(target, add) {
    noGps = 0;
    try {
      const { photos_without_gps: missing = 0 } = (await add()) ?? {};
      if (doc === target) noGps = missing;
    } catch (e) {
      if (doc !== target) return;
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

  /** Attend l'état `asked` du rapport du projet affiché, puis le suit jusqu'à sa fin. */
  async function follow(asked) {
    const target = doc;
    clearTimeout(timer);
    let s = null;
    let failure = null;
    try {
      s = await asked;
    } catch (e) {
      failure = e?.message ?? String(e);
    }
    if (gone || doc !== target) return;
    clearTimeout(timer);
    report = s;
    if (s?.state === "failed") failure = s.error?.message ?? s.error?.code ?? "";
    if (failure !== null) error = failure;
    if (s?.state === "running") timer = setTimeout(() => follow(exporter.status()), POLL_MS);
  }

  // REQ-11 : la coquille demande où enregistrer, puis `visit.report` écrit le PDF.
  function visit() {
    error = null;
    report = null;
    return follow(exporter.start({ format: VISIT_REPORT, options: {} }));
  }
  const cancel = () => follow(exporter.cancel().then(() => exporter.status()));
  onDestroy(() => {
    gone = true;
    clearTimeout(timer);
  });
</script>

<section class="defects" aria-label={t("panel-defects-name")} data-defects-panel>
  <div class="actions">
    <button type="button" data-defect-sort={order ?? "number"} disabled={!defects.length} onclick={nextOrder}>
      {t(`defect-panel-sort-${order ?? "number"}`)}
    </button>
    <button type="button" data-defect-report disabled={!defects.length || running} onclick={visit}>{t("defect-panel-report")}</button>
  </div>
  {#if error ?? listError}<p class="error" role="alert" data-defect-error>{error ?? listError}</p>{/if}
  {#if noGps}<p class="report" role="status" data-defect-no-gps>{t("defect-panel-no-gps", { count: noGps })}</p>{/if}
  {#if running}
    <p class="report" role="status" data-defect-report-state="running">
      <progress max="100" value={report.percent ?? 0} aria-label={t("defect-panel-report")}></progress>
      {#if report.cancellable}<button type="button" data-defect-report-cancel onclick={cancel}>{t("export-dialog-cancel")}</button>{/if}
    </p>
  {:else if report?.state === "done"}
    <div class="report" data-defect-report-state="done"><WrittenFile path={report.path ?? ""} {t} /></div>
  {/if}
  {#if !defects.length}
    <p class="empty">{t("defect-panel-empty")}</p>
  {:else}
    <p class="empty">{t("defect-panel-drop-hint")}</p>
    <label class="gps"><input type="checkbox" data-defect-keep-gps bind:checked={keepGps} /> {t("defect-panel-keep-gps")}</label>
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
          {#if d.photos.length}
            <span class="thumbs">
              {#each d.photos.slice(0, SHOWN_PHOTOS) as p (p.asset_id)}
                {#if images[p.asset_id]}
                  <img src={images[p.asset_id]} alt={photoName(p)} title={photoName(p)} data-defect-thumb={p.asset_id} />
                {:else}
                  {@const broken = images[p.asset_id] === null}
                  {@const text = broken ? t("defect-panel-photo-unreadable", { name: photoName(p) }) : photoName(p)}
                  <span class="thumb" class:missing={broken} role="img" aria-label={text} title={text} data-defect-thumb-empty={p.asset_id}>{broken ? "?" : ""}</span>
                {/if}
              {/each}
              {#if d.photos.length > SHOWN_PHOTOS}<span class="meta more" data-defect-more>+{d.photos.length - SHOWN_PHOTOS}</span>{/if}
            </span>
          {/if}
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
  .severity { font-size: 0.846rem; padding: 0 6px; border: 1px solid var(--line); border-radius: var(--radius-badge); background: var(--surface-pressed); color: var(--ink); }
  .severity[data-severity="2"] { border-color: var(--warn); }
  .severity[data-severity="3"] { border-color: var(--warn); background: var(--warn); color: var(--surface-panel); }
  .meta { color: var(--muted); font-size: 0.923rem; flex-basis: 100%; }
  .thumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; flex-basis: 100%; }
  .thumbs img, .thumb { width: 40px; height: 40px; object-fit: cover; border: 1px solid var(--line); background: var(--surface-pressed); }
  .thumb.missing { display: inline-flex; align-items: center; justify-content: center; border-style: dashed; color: var(--muted); }
  .more { flex-basis: auto; }
  .photo, .delete { min-width: 24px; min-height: 24px; display: inline-flex; align-items: center; justify-content: center; border: none; background: none; }
  .photo { position: relative; }
  .photo input { position: absolute; inset: 0; opacity: 0; width: 100%; cursor: pointer; }
  .photo:focus-within { outline: 2px solid var(--accent); }
  .gps { display: flex; gap: 6px; align-items: center; min-height: 24px; }
  .error { color: var(--warn); margin: 2px 0; }
  .report { display: flex; gap: 6px; align-items: center; margin: 2px 0; }
  .empty { color: var(--muted); margin: 2px 0; }
</style>
