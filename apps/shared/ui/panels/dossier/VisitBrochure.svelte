<script>
  // Brochure de visite (S11.10/REQ-19) : version, aperçu page par page, image et texte de chaque
  // page, rubriques, énergie, contact, puis PDF. Les pages viennent de `dossier.preview` ; le PDF
  // de `dossier.generate`. Rien n'est calculé ici.
  import { onMount } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import {
    SECTION_KEYS,
    VISIT_SECTIONS,
    WARNING_KEYS,
    defaults,
    fileStem,
    imageChoice,
    imageMode,
    restore,
    visitArgs,
  } from "./dossier.js";

  let { state: app, t } = $props();

  /** Période de lecture de l'avancement, en millisecondes. */
  const POLL_MS = 150;
  const CLASSES = ["A", "B", "C", "D", "E", "F", "G"];

  let v = $state(defaults());
  let page = $state(1);
  let preview = $state(null);
  /** Réglages de l'aperçu affiché : différents, il est à refaire. */
  let shown = $state("");
  let task = $state(null);
  let running = $state(null);
  let error = $state(null);
  let result = $state(null);
  let cancelled = $state(false);
  let available = $state(true);
  /** Réglages gardés relus : avant, un choix serait écrasé. */
  let ready = $state(false);
  let timer = null;
  let alive = true;

  let project = $derived(app?.status?.project ?? null);
  let stamp = $derived(`${app?.status?.history_len ?? 0}/${app?.status?.history_applied ?? 0}/${project ?? ""}`);
  let args = $derived(visitArgs($state.snapshot(v)));
  let stale = $derived(preview !== null && shown !== `${stamp}|${JSON.stringify(args)}`);
  let images = $derived((preview?.slots ?? []).filter((s) => s.page === preview.page));
  let texts = $derived((preview?.texts ?? []).filter((s) => s.page === preview.page));

  onMount(() => {
    (async () => {
      try {
        const kept = await api.panelMemory("dossier");
        if (alive) v = restore(kept);
      } catch {
        available = false;
      }
      ready = true;
    })();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  });

  const wait = () => new Promise((r) => (timer = setTimeout(r, POLL_MS)));

  /** Lance une lecture longue et rend sa sortie ; `null` si elle est annulée ou refusée. */
  async function run(name, command, input) {
    running = name;
    error = null;
    result = null;
    cancelled = false;
    try {
      task = await api.startTask(command, input);
      while (alive && task?.state === "running") {
        await wait();
        task = await api.taskStatus();
      }
      if (task?.state === "done") return task.output;
      if (task?.state === "failed") error = task.error?.message ?? task.error?.code ?? "";
      cancelled = task?.state === "cancelled";
    } catch (e) {
      error = e?.message ?? String(e);
    } finally {
      running = null;
    }
    return null;
  }

  async function show(n) {
    const key = `${stamp}|${JSON.stringify(args)}`;
    const out = await run("preview", "dossier.preview", { ...args, page: n });
    // Moins de pages qu'avant (rubrique retirée) : retour à la première.
    if (!out && n > 1 && task?.error?.code === "page_not_found") return show(1);
    if (out) {
      preview = out;
      page = out.page;
      shown = key;
    }
  }

  async function write() {
    let path;
    try {
      path = await api.pickFile(["pdf"], `${fileStem(project)}.pdf`);
    } catch (e) {
      error = e?.message ?? String(e);
      return;
    }
    if (!path) return;
    api.setPanelMemory("dossier", $state.snapshot(v)).catch(() => {});
    result = await run("write", "dossier.generate", { ...args, path });
  }

  async function setImage(key, mode) {
    if (mode === "file") {
      const path = await api.pickFile(["png", "jpg", "jpeg", "webp"]);
      if (path) v.images[key] = { path };
      return;
    }
    const choice = imageChoice(mode);
    if (choice) v.images[key] = choice;
    else delete v.images[key];
  }

  function setText(slot, text) {
    if (text.trim() && text !== slot.text) v.texts[slot.key] = text;
    else if (!text.trim()) delete v.texts[slot.key];
  }

  function toggle(id, on) {
    v.hidden = on ? v.hidden.filter((s) => s !== id) : [...v.hidden, id];
  }
</script>

<div class="visit" data-dossier-visit>
  <p class="hint">{t("panel-dossier-visit-hint")}</p>
  {#if !available}
    <p class="hint" role="note" data-dossier-desktop-only>{t("panel-dossier-desktop-only")}</p>
  {:else if ready}
    <fieldset class="choices">
      <legend>{t("panel-dossier-length")}</legend>
      {#each ["full", "short"] as l (l)}
        <label>
          <input type="radio" name="dossier-length" value={l} data-dossier-length={l} bind:group={v.length} />
          {t(l === "full" ? "panel-dossier-length-full" : "panel-dossier-length-short")}
        </label>
      {/each}
    </fieldset>

    <div class="stage" data-dossier-stage>
      {#if preview}
        <img
          class:stale
          src={`data:image/png;base64,${preview.image}`}
          alt={t("panel-dossier-page-alt", { page: preview.page, title: preview.title })}
        />
      {:else}
        <p class="hint">{t("panel-dossier-preview-empty")}</p>
      {/if}
    </div>
    <div class="pager">
      <button
        type="button"
        data-dossier-previous
        aria-label={t("panel-dossier-previous")}
        disabled={!preview || preview.page <= 1 || running !== null}
        onclick={() => show(page - 1)}>‹</button
      >
      <span aria-live="polite" data-dossier-page>
        {#if preview}{t("panel-dossier-page", { page: preview.page, pages: preview.pages })}{/if}
      </span>
      <button
        type="button"
        data-dossier-next
        aria-label={t("panel-dossier-next")}
        disabled={!preview || preview.page >= preview.pages || running !== null}
        onclick={() => show(page + 1)}>›</button
      >
    </div>
    <button type="button" data-dossier-preview disabled={!project || running !== null} onclick={() => show(page)}>
      {t(preview ? "panel-dossier-refresh" : "panel-dossier-preview")}
    </button>
    {#if stale}<p class="hint" data-dossier-stale>{t("panel-dossier-stale")}</p>{/if}

    {#if running}
      <div class="progress" data-dossier-progress>
        <progress max="100" value={task?.percent ?? 0} aria-label={t("panel-dossier-busy")}></progress>
        <button type="button" data-dossier-cancel onclick={() => api.cancelTask()}>{t("export-dialog-cancel")}</button>
      </div>
      <p class="hint">{t(running === "write" ? "panel-dossier-busy-write" : "panel-dossier-busy-preview")}</p>
    {/if}
    {#if cancelled}<p class="hint" role="status">{t("panel-dossier-cancelled")}</p>{/if}
    {#if error}<p class="error" role="alert" data-dossier-error>{error}</p>{/if}

    {#each images as s (s.key)}
      <label class="field">
        <span>{t("panel-dossier-image", { title: s.title })}</span>
        <select
          data-dossier-image={s.key}
          value={imageMode(v.images[s.key])}
          onchange={(e) => setImage(s.key, e.currentTarget.value)}
        >
          <option value="auto">{t("panel-dossier-image-auto")}</option>
          <option value="view">{t("panel-dossier-image-view")}</option>
          <option value="file">{t("panel-dossier-image-file")}</option>
        </select>
      </label>
      {#if v.images[s.key]?.path}<p class="hint path">{v.images[s.key].path}</p>{/if}
    {/each}
    {#each texts as s (s.key)}
      <label class="field">
        <span>{t("panel-dossier-text", { title: s.title })}</span>
        <textarea
          rows="5"
          data-dossier-text={s.key}
          value={v.texts[s.key] ?? s.text}
          onchange={(e) => setText(s, e.currentTarget.value)}
        ></textarea>
      </label>
      {#if v.texts[s.key]}
        <button type="button" class="link" onclick={() => delete v.texts[s.key]}>{t("panel-dossier-text-reset")}</button>
      {/if}
    {/each}

    <label class="field">
      <span>{t("panel-dossier-energy")}</span>
      <select data-dossier-energy bind:value={v.energy}>
        <option value="">{t("panel-dossier-energy-none")}</option>
        {#each CLASSES as c (c)}<option value={c}>{c}</option>{/each}
      </select>
    </label>
    <label class="field">
      <span>{t("panel-dossier-equipment")}</span>
      <select data-dossier-equipment bind:value={v.equipment}>
        <option value="">{t("panel-dossier-equipment-auto")}</option>
        <option value="kept">{t("panel-dossier-equipment-kept")}</option>
        <option value="new">{t("panel-dossier-equipment-new")}</option>
      </select>
    </label>

    <details>
      <summary>{t("panel-dossier-contact")}</summary>
      <label class="field">
        <span>{t("panel-dossier-contact-name")}</span>
        <input data-dossier-contact="name" autocomplete="off" bind:value={v.contact.name} />
      </label>
      <label class="field">
        <span>{t("panel-dossier-contact-phone")}</span>
        <input data-dossier-contact="phone" type="tel" autocomplete="off" bind:value={v.contact.phone} />
      </label>
      <label class="field">
        <span>{t("panel-dossier-contact-email")}</span>
        <input data-dossier-contact="email" type="email" autocomplete="off" bind:value={v.contact.email} />
      </label>
      <label class="check">
        <input type="checkbox" data-dossier-address bind:checked={v.address} />
        {t("panel-dossier-address")}
      </label>
    </details>
    <details>
      <summary>{t("panel-dossier-sections")}</summary>
      {#each VISIT_SECTIONS as s (s)}
        {@const missing = preview?.missing_sections?.includes(s) && !v.hidden.includes(s)}
        <label class="check" class:missing>
          <input
            type="checkbox"
            data-dossier-section={s}
            checked={!v.hidden.includes(s)}
            onchange={(e) => toggle(s, e.currentTarget.checked)}
          />
          {t(SECTION_KEYS[s])}{#if missing}&nbsp;: {t("panel-dossier-section-empty")}{/if}
        </label>
      {/each}
    </details>

    <button type="button" class="primary" data-dossier-write disabled={!project || running !== null} onclick={write}>
      {t("panel-dossier-write")}
    </button>
    {#if result}
      <div data-dossier-result role="status">
        <p>{t("panel-dossier-done", { pages: result.pages, path: result.path })}</p>
        {#if result.missing_sections?.length}
          <p>{t("panel-dossier-missing")} {result.missing_sections.map((s) => t(SECTION_KEYS[s] ?? s)).join(", ")}</p>
        {/if}
      </div>
    {/if}
    {#if (result ?? preview)?.warnings?.length}
      <ul class="warnings">
        {#each (result ?? preview).warnings as w, i (i)}
          <li data-dossier-warning={w.code}>
            {WARNING_KEYS[w.code] ? t(WARNING_KEYS[w.code]) : w.code}{w.rule_id ? ` (${w.rule_id})` : ""}{w.detail ? ` : ${w.detail}` : ""}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .visit { display: flex; flex-direction: column; gap: 6px; }
  .hint { color: var(--muted); margin: 0; font-size: 0.923rem; }
  .path { overflow-wrap: anywhere; }
  .choices { display: flex; flex-wrap: wrap; gap: 4px 14px; border: 0; margin: 0; padding: 0; }
  .choices legend { padding: 0 0 2px; }
  .choices label, .check { display: flex; gap: 6px; align-items: center; min-height: 24px; }
  .missing { color: var(--muted); }
  .stage { display: grid; place-items: center; aspect-ratio: 210 / 297; border: 1px solid var(--line); overflow: hidden; }
  .stage .hint { padding: 16px; text-align: center; }
  .stage img { width: 100%; height: 100%; object-fit: contain; }
  .stage img.stale { opacity: 0.55; }
  .pager { display: flex; align-items: center; justify-content: space-between; }
  .pager button { min-width: 32px; min-height: 28px; font-size: 1.231rem; line-height: 1; }
  .progress { display: flex; gap: 8px; align-items: center; }
  .progress progress { flex: 1; min-width: 0; }
  .field { display: flex; flex-direction: column; gap: 2px; }
  input:not([type="checkbox"]):not([type="radio"]), select, textarea { font: inherit; width: 100%; box-sizing: border-box; min-height: 28px; }
  textarea { resize: vertical; }
  button { min-height: 28px; }
  .link { align-self: flex-start; }
  summary { cursor: pointer; min-height: 24px; }
  details > * + * { margin-top: 4px; }
  .error { color: var(--warn); margin: 0; }
  .warnings { margin: 0; padding-left: 16px; color: var(--warn); }
</style>
