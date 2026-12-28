<script>
  // Dialogue Exporter et imprimer (S24.16), même composant dans le bureau et le navigateur
  // (INV-2). Formats, options et feuilles viennent du cœur, générés depuis le registre : un
  // nouvel export apparaît sans toucher ce composant. `exporter` est fourni par la coquille :
  // dialog(), start(request), status(), cancel(), print(sheetIds), close().
  import { onMount } from "svelte";
  import { initialValues, convert, buildRequest, ready } from "./export.js";
  import WrittenFile from "./WrittenFile.svelte";

  let { exporter, t, mode = "export" } = $props();

  /** Période de lecture de l'avancement d'un export long, en millisecondes. */
  const POLL_MS = 150;

  let dialog = $state(null);
  let selected = $state(null);
  let values = $state({});
  let checked = $state([]);
  let status = $state(null);
  let error = $state(null);
  let notice = $state(null);
  /** Fichier écrit par le dernier export. */
  let written = $state(null);
  let printing = $state(false);
  let timer = null;

  let format = $derived(dialog?.formats.find((f) => f.id === selected) ?? null);
  let running = $derived(status?.state === "running");
  let showSheets = $derived(mode === "print" || Boolean(format?.sheets));

  function choose(id) {
    selected = id;
    values = initialValues(dialog.formats.find((f) => f.id === id));
  }

  onMount(() => {
    (async () => {
      try {
        dialog = await exporter.dialog();
        checked = dialog.sheets.map((s) => s.sheet_id);
        const first = mode === "print" ? "pdf" : (dialog.format ?? dialog.formats[0]?.id);
        if (first && dialog.formats.some((f) => f.id === first)) choose(first);
      } catch (e) {
        error = e?.message ?? String(e);
      }
    })();
    return () => clearTimeout(timer);
  });

  function toggle(id, on) {
    checked = on ? [...checked.filter((c) => c !== id), id] : checked.filter((c) => c !== id);
    // Garde l'ordre des feuilles du projet.
    const order = dialog.sheets.map((s) => s.sheet_id);
    checked.sort((a, b) => order.indexOf(a) - order.indexOf(b));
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
      // REQ-08 : message traduit, options gardées telles que saisies.
      error = s.error?.message ?? s.error?.code ?? "";
    }
  }

  async function run() {
    error = null;
    notice = null;
    written = null;
    try {
      follow(await exporter.start(buildRequest(format, values, checked)));
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  async function print() {
    error = null;
    notice = null;
    written = null;
    printing = true;
    try {
      await exporter.print(dialog.sheets.length ? [...checked] : null);
      notice = t("print-dialog-sent");
    } catch (e) {
      error = e?.message ?? String(e);
    } finally {
      printing = false;
    }
  }

  async function cancel() {
    await exporter.cancel();
    follow(await exporter.status());
  }
</script>

<section class="export" data-export-dialog={mode} aria-label={t(mode === "print" ? "print-dialog-title" : "export-dialog-title")}>
  <h1>{t(mode === "print" ? "print-dialog-title" : "export-dialog-title")}</h1>
  {#if dialog}
    <div class="columns">
      {#if mode === "export"}
        <nav class="formats" aria-label={t("export-dialog-formats")}>
          {#each dialog.formats as f (f.id)}
            <button
              type="button"
              data-format={f.id}
              aria-pressed={f.id === selected}
              disabled={running}
              onclick={() => choose(f.id)}
            >
              <span class="name">{f.name}</span>
              <span class="ext">{f.extensions.join(" ")}</span>
            </button>
          {/each}
        </nav>
      {/if}
      <div class="body">
        {#if mode === "export" && format?.options.length}
          <fieldset class="options" data-options={format.id} disabled={running}>
            <legend>{t("export-dialog-options")}</legend>
            {#each format.options as o (o.name)}
              <label data-option={o.name}>
                <span>{o.label}{#if o.required}&nbsp;*{/if}</span>
                {#if o.kind === "boolean"}
                  <input
                    type="checkbox"
                    checked={values[o.name] === true}
                    onchange={(e) => (values[o.name] = e.currentTarget.checked)}
                  />
                {:else if o.kind === "choice"}
                  <select
                    value={values[o.name] === null || values[o.name] === undefined ? "" : String(values[o.name])}
                    onchange={(e) => (values[o.name] = convert(o, e.currentTarget.value))}
                  >
                    {#if !o.required}<option value="">{t("export-dialog-default")}</option>{/if}
                    {#each o.choices as c (String(c.value))}
                      <option value={String(c.value)}>{c.label}</option>
                    {/each}
                  </select>
                {:else}
                  <input
                    type={o.kind === "number" || o.kind === "integer" ? "number" : "text"}
                    min={o.minimum ?? undefined}
                    max={o.maximum ?? undefined}
                    value={values[o.name] ?? ""}
                    onchange={(e) => (values[o.name] = convert(o, e.currentTarget.value))}
                  />
                {/if}
              </label>
            {/each}
          </fieldset>
        {/if}
        {#if mode === "export" && format?.folder}<p data-export-hint>{format.folder.hint}</p>{/if}
        {#if showSheets}
          <fieldset class="sheets" data-sheets disabled={running}>
            <legend>{t("export-dialog-sheets")}</legend>
            {#each dialog.sheets as s (s.sheet_id)}
              <label>
                <input
                  type="checkbox"
                  data-sheet={s.sheet_id}
                  checked={checked.includes(s.sheet_id)}
                  onchange={(e) => toggle(s.sheet_id, e.currentTarget.checked)}
                />
                {s.name}
              </label>
            {:else}
              <p class="muted">{t("export-dialog-no-sheets")}</p>
            {/each}
          </fieldset>
        {/if}
        {#if dialog.can_print}
          <!-- REQ-12 : l'échelle des feuilles ne tient qu'à 100 %. -->
          <p class="scale" data-print-scale role="note">{t("print-dialog-scale")}</p>
        {/if}
        {#if running}
          <div class="progress" data-progress>
            <progress max="100" value={status.percent}></progress>
            <span>{t("export-dialog-progress", { percent: status.percent })}</span>
            {#if status.message}<span class="muted">{status.message}</span>{/if}
          </div>
        {/if}
      </div>
    </div>
    <!-- Hors de la liste qui défile : la fin de l'export se lit toujours en entier. -->
    <div class="outcome">
      {#if error}<p class="error" role="alert" data-export-error>{error}</p>{/if}
      {#if written}<div data-export-written>{#key written}<WrittenFile path={written} {t} />{/key}</div>{/if}
      {#if notice}<p class="notice" role="status" data-export-notice>{notice}</p>{/if}
    </div>
    <footer>
      {#if running && status.cancellable}
        <button type="button" data-action="cancel-export" onclick={cancel}>{t("export-dialog-cancel")}</button>
      {/if}
      <span class="spacer"></span>
      {#if mode === "export"}
        <button
          type="button"
          class="primary"
          data-action="export"
          disabled={running || !ready(format, checked, dialog.sheets, values)}
          onclick={run}
        >
          {t("export-dialog-export")}
        </button>
      {/if}
      {#if dialog.can_print}
        <button
          type="button"
          class={mode === "print" ? "primary" : ""}
          data-action="print"
          disabled={printing || (dialog.sheets.length > 0 && checked.length === 0)}
          onclick={print}
        >
          {t("export-dialog-print")}
        </button>
      {/if}
      <button type="button" data-action="close" disabled={running} onclick={() => exporter.close()}>
        {t("export-dialog-close")}
      </button>
    </footer>
  {:else if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>

<style>
  /* Beaucoup de feuilles ou d'options : la liste défile, les boutons restent à l'écran. */
  .export { display: flex; flex-direction: column; gap: 8px; padding: 12px; min-width: min(520px, 100%); max-height: 90vh; box-sizing: border-box; color: var(--ink); background: var(--paper); }
  h1 { font-family: var(--font-title); font-size: 1.385rem; margin: 0; }
  .columns { display: flex; gap: 12px; min-height: 0; overflow-y: auto; }
  .formats { display: flex; flex-direction: column; gap: 2px; min-width: 160px; }
  .formats button { display: flex; justify-content: space-between; gap: 8px; text-align: left; }
  .formats button[aria-pressed="true"] { border-color: var(--accent); }
  .formats button[aria-pressed="true"] .ext { color: inherit; }
  .ext { color: var(--muted); font-size: 0.923rem; }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 8px; }
  fieldset { border: 1px solid var(--line); border-radius: var(--radius-medium); display: flex; flex-direction: column; gap: 4px; }
  label { display: flex; justify-content: space-between; gap: 8px; align-items: center; }
  .sheets label { justify-content: flex-start; }
  .scale { font-weight: 600; }
  .progress { display: flex; align-items: center; gap: 8px; }
  .muted { color: var(--muted); }
  .error { color: var(--warn); }
  .outcome { flex-shrink: 0; }
  footer { display: flex; gap: 6px; }
  .spacer { flex: 1; }
</style>
