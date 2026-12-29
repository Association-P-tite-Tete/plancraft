<script>
  // Fenêtre Imprimer (S24.16) : les feuilles du projet, sur papier ou dans un PDF, même composant
  // dans le bureau et le navigateur (INV-2). `exporter` est fourni par la coquille.
  import { onMount, tick } from "svelte";
  import "./frame.css";
  import { buildRequest, initialValues, ready } from "./export.js";
  import { dismiss, focused, pressedOnce, takeFocus } from "./keyboard.js";
  import { createJob } from "./job.svelte.js";
  import Icon from "../Icon.svelte";
  import Done from "./Done.svelte";
  import JobState from "./JobState.svelte";
  import Options from "./Options.svelte";
  import SheetPicker from "./SheetPicker.svelte";

  let { exporter, t } = $props();

  const PDF = "pdf";
  // svelte-ignore state_referenced_locally
  const job = createJob(exporter, (key) => t(key));

  let dialog = $state(null);
  let target = $state("paper");
  let checked = $state([]);
  let values = $state({});
  let printing = $state(false);
  let title = $state(null);
  /** Phrase de fin d'une impression sur papier. */
  let sent = $state(null);

  let format = $derived(dialog?.formats.find((f) => f.id === PDF) ?? null);
  let sheets = $derived(dialog?.sheets ?? []);
  let all = $derived(checked.length === sheets.length);
  let busy = $derived(printing || job.running);
  let count = $derived(checked.length > 1 ? "print-dialog-print-many" : checked.length ? "print-dialog-print-one" : "print-dialog-print");

  onMount(() => {
    takeFocus(title);
    (async () => {
      try {
        dialog = await exporter.dialog();
        checked = dialog.sheets.map((s) => s.sheet_id);
        values = initialValues(format);
      } catch (e) {
        job.fail(e);
      }
    })();
    return job.stop;
  });

  async function cancel() {
    await job.cancel();
    await tick();
    title.focus();
  }

  async function print() {
    job.reset();
    printing = true;
    try {
      const opened = await exporter.print([...checked]);
      sent = t(opened ? "print-dialog-opened" : "print-dialog-sent");
    } catch (e) {
      job.fail(e);
    } finally {
      printing = false;
    }
  }
</script>

<svelte:window onkeydown={(e) => dismiss(e, title, busy, exporter.close)} />

<section class="export-window" data-export-dialog="print" aria-label={t("print-dialog-title")}>
  <header>
    <h1 tabindex="-1" bind:this={title}>{t("print-dialog-title")}</h1>
    <p>{t("print-dialog-subtitle")}</p>
  </header>
  {#if sent || job.written}
    <Done path={job.written} message={sent} {t} />
  {:else if dialog && !sheets.length}
    <main><p data-export-hint>{t("export-dialog-no-sheets")}</p></main>
  {:else if dialog}
    <main>
      <h2 id="print-where">{t("print-dialog-where")}</h2>
      <div class="targets" role="group" aria-labelledby="print-where">
        {#each [["paper", "print"], ["pdf", "sheet"]] as [id, icon] (id)}
          <button type="button" data-print-target={id} aria-pressed={target === id} disabled={busy} onclick={() => (target = id)}>
            <Icon id={icon} size={28} />
            <span><b>{t(`print-dialog-${id}`)}</b><small>{t(`print-dialog-${id}-hint`)}</small></span>
          </button>
        {/each}
      </div>
      <div class="which">
        <h2>{t("print-dialog-which")}</h2>
        {#if sheets.length > 1}
          <button type="button" class="link" data-check-all disabled={busy} onclick={() => (checked = all ? [] : sheets.map((s) => s.sheet_id))}>
            {t(all ? "print-dialog-check-none" : "print-dialog-check-all")}
          </button>
        {/if}
      </div>
      <SheetPicker {sheets} {checked} set={(ids) => (checked = ids)} image={exporter.sheetImage} disabled={busy} label={t("print-dialog-which")} />
      <div class="after">
        {#if target === "paper"}
          <!-- REQ-12 : l'échelle des feuilles ne tient qu'à 100 %. -->
          <p class="scale" data-print-scale role="note">{t("print-dialog-scale")}</p>
        {:else if format}
          <div class="options"><Options {format} bind:values disabled={busy} {t} /></div>
        {/if}
      </div>
    </main>
  {:else}
    <main></main>
  {/if}
  {#if !sent && !job.written && (busy || job.error || job.notice)}
    <div class="state">
      <JobState {job} {t} />
      {#if printing}<p role="status">{t("print-dialog-preparing")}</p>{/if}
    </div>
  {/if}
  <footer>
    {#if sent || job.written}
      <button type="button" class="plain" data-action="close" onclick={(e) => pressedOnce(e) && exporter.close()}>{t("export-dialog-close")}</button>
    {:else}
      {#if job.running && job.status.cancellable}
        <button type="button" data-action="cancel-export" use:focused onclick={cancel}>{t("export-dialog-cancel")}</button>
      {:else}
        <button type="button" data-action="close" disabled={busy} onclick={() => exporter.close()}>{t("export-dialog-cancel")}</button>
      {/if}
      {#if dialog?.can_print}
        {#if target === "paper"}
          <button type="button" class="primary" data-action="print" disabled={busy || !checked.length} onclick={print}>
            {t(count, { count: checked.length })}
          </button>
        {:else}
          <button
            type="button"
            class="primary"
            data-action="export"
            disabled={busy || !checked.length || !ready(format, checked, sheets, values)}
            onclick={() => job.start(buildRequest(format, values, checked))}
          >
            {t("print-dialog-save-pdf")}
          </button>
        {/if}
      {/if}
    {/if}
  </footer>
</section>

<style>
  h2 { margin: 0 0 8px; font-family: inherit; font-size: inherit; }
  .targets { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 12px; margin-bottom: 20px; }
  .targets button { gap: 12px; padding: 12px 14px; text-align: left; border-color: var(--line); border-radius: var(--radius-large); background: var(--surface-panel); }
  .targets button:hover { background: var(--surface-hover); }
  .targets button[aria-pressed="true"] { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); background: var(--surface-pressed); }
  b, small { display: block; font-weight: 600; }
  small { font-size: 0.929em; font-weight: 400; }
  .which { display: flex; justify-content: space-between; align-items: baseline; }
  .link { padding: 2px 0; color: var(--accent); }
  .after { margin-top: 16px; }
  .scale { margin: 0; color: var(--muted); }
  .options { max-width: 320px; }
  .state { padding: 8px 24px; }
  .state p { margin: 0; }
</style>
