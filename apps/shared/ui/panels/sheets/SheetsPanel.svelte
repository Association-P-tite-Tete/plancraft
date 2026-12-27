<script>
  // Panneau Feuilles (S24.11) : liste des feuilles dans leur ordre, nouvelle feuille au papier
  // du profil du projet, ordre, ouverture en onglet ; pour la feuille ouverte, vues et
  // nomenclatures à poser au clic, échelle de la fenêtre choisie, cartouche et révisions.
  // Tout passe par le registre (`ui_call`), sauf la pose en attente (`ui_sheet_place`).
  import { onMount } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import { SCALES, paperFormat, sheetOf, selectedViewport, nextName } from "./sheets.js";

  let { state: app, t, run } = $props();

  let sheets = $state([]);
  let views = $state([]);
  let paper = $state("A3");
  let revision = $state("");

  let edit = $derived(app?.sheet_edit ?? null);
  let open = $derived(sheetOf(sheets, edit?.sheet_id));
  let viewport = $derived(selectedViewport(open, edit?.selected));
  let stamp = $derived(`${app?.status?.history_len ?? 0}/${app?.status?.history_applied ?? 0}/${app?.status?.project ?? ""}`);

  async function load() {
    if (!app?.status?.project) {
      sheets = [];
      views = [];
      return;
    }
    try {
      sheets = (await api.call("sheet.list", {})).sheets ?? [];
      views = (await api.call("view.list", {})).views ?? [];
      paper = paperFormat((await api.call("project.get_locale", {})).locale?.paper);
    } catch {
      sheets = [];
    }
  }

  onMount(load);
  $effect(() => {
    stamp;
    load();
  });

  const call = (command, args) => run(api.call(command, args));
  const create = () =>
    call("sheet.create", { name: nextName(t("panel-sheets-new-name"), sheets), format: paper, orientation: "landscape" });
  const move = (s, by) => call("sheet.update", { sheet_id: s.sheet_id, order: s.number + by });
  const show = (s) => call("ui.views.open", { view: { kind: "sheet", id: s.sheet_id } });
  const place = (kind, id) => run(api.sheetPlace(kind, id));
  const setScale = (value) => call("viewport.update", { viewport_id: viewport.viewport_id, scale: Number(value) });
  const setField = (name, value) => call("titleblock.set_fields", { sheet_id: open.sheet_id, fields: { [name]: value } });
  async function addRevision() {
    await call("sheet.revision.add", { sheet_ids: [open.sheet_id], description: revision.trim() });
    revision = "";
  }
</script>

<section class="sheets" aria-label={t("panel-sheets-name")} data-sheets-panel>
  <header>
    <h2>{t("panel-sheets-name")}</h2>
    <button type="button" data-sheet-new disabled={!app?.status?.project} onclick={create}>{t("panel-sheets-new")}</button>
  </header>
  <ol class="list">
    {#each sheets as s, i (s.sheet_id)}
      <li data-sheet-row={s.sheet_id} aria-current={s.sheet_id === open?.sheet_id ? "page" : undefined}>
        <button type="button" class="open" onclick={() => show(s)}>
          <span class="num">{s.number}</span>
          <span class="name">{s.name}</span>
          <span class="meta">{s.format} · {t("panel-sheets-viewports", { count: s.viewports.length })}</span>
        </button>
        <button type="button" data-sheet-up={s.sheet_id} disabled={i === 0} aria-label={t("panel-sheets-up")} onclick={() => move(s, -1)}>↑</button>
        <button type="button" data-sheet-down={s.sheet_id} disabled={i === sheets.length - 1} aria-label={t("panel-sheets-down")} onclick={() => move(s, 1)}>↓</button>
      </li>
    {/each}
  </ol>

  {#if open}
    <h3>{t("panel-sheets-place")}</h3>
    {#if edit?.placing}
      <p class="hint" role="status" data-sheet-placing>
        {t("sheet-editor-placing")}
        <button type="button" onclick={() => place(null, null)}>{t("sheet-editor-cancel")}</button>
      </p>
    {/if}
    <ul class="drops">
      {#each views as v (v.view_id)}
        <li><button type="button" data-place-view={v.view_id} onclick={() => place("view", v.view_id)}>{v.name}</button></li>
      {/each}
      {#each edit?.schedules ?? [] as s (s.schedule_id)}
        <li><button type="button" data-place-schedule={s.schedule_id} onclick={() => place("schedule", s.schedule_id)}>{s.name}</button></li>
      {/each}
    </ul>

    {#if viewport}
      <h3>{viewport.view_name ?? t("sheet-editor-viewport")}</h3>
      <label>
        {t("sheet-editor-scale")}
        <select data-viewport-scale value={String(viewport.scale_override ?? viewport.scale ?? "").replace(/^1:/, "")} onchange={(e) => setScale(e.currentTarget.value)}>
          {#each SCALES as d}
            <option value={String(d)}>1:{d}</option>
          {/each}
        </select>
      </label>
      {#if viewport.clipped}
        <p class="warn" role="alert" data-viewport-clipped>{t("sheet-editor-clipped")}</p>
      {/if}
      {#if viewport.hidden_names?.length}
        <p class="warn" role="alert" data-names-hidden>{t("sheet-editor-names-hidden", { names: viewport.hidden_names.join(", ") })}</p>
      {/if}
    {/if}

    {#if open.titleblock}
      <h3>{t("sheet-editor-titleblock")}</h3>
      <dl class="fields">
        {#each open.titleblock.fields.filter((f) => f.name !== "logo") as f (f.name)}
          <dt>{f.label}</dt>
          <dd>
            {#if f.free}
              <input data-titleblock-field={f.name} value={f.value} onchange={(e) => setField(f.name, e.currentTarget.value)} />
            {:else}
              <input data-titleblock-auto={f.name} value={f.value} readonly aria-readonly="true" />
            {/if}
          </dd>
        {/each}
      </dl>
    {/if}

    <h3>{t("sheet-editor-revisions")}</h3>
    <ul class="revisions">
      {#each open.revisions as r}
        <li>{r.index} · {r.date} · {r.description}</li>
      {/each}
    </ul>
    <div class="revision">
      <input data-revision-text placeholder={t("sheet-editor-revision-placeholder")} bind:value={revision} />
      <button type="button" data-revision-add disabled={!revision.trim()} onclick={addRevision}>{t("sheet-editor-revision-add")}</button>
    </div>
  {/if}
</section>

<style>
  .sheets { display: flex; flex-direction: column; gap: 4px; padding: 0 8px 8px; overflow: auto; }
  header { display: flex; align-items: center; justify-content: space-between; }
  .list, .drops, .revisions { list-style: none; margin: 0; padding: 0; }
  .list li { display: flex; align-items: center; }
  .list li[aria-current="page"] { background: var(--surface-pressed); }
  .open { flex: 1; justify-content: flex-start; gap: 6px; }
  .num { font-variant-numeric: tabular-nums; color: var(--muted); }
  .meta { margin-left: auto; color: var(--muted); font-size: 0.923rem; }
  h3 { font-size: 0.923rem; color: var(--muted); margin: 8px 0 2px; }
  .fields { display: grid; grid-template-columns: auto 1fr; gap: 2px 6px; margin: 0; }
  .fields dd { margin: 0; }
  .fields input, .revision input { width: 100%; font: inherit; }
  input[readonly] { color: var(--muted); background: transparent; }
  .revision { display: flex; gap: 4px; }
  .warn { color: var(--warn); margin: 2px 0; }
  .hint { color: var(--muted); margin: 2px 0; }
</style>
