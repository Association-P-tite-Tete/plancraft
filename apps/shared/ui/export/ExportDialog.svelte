<script>
  // Fenêtre Exporter (S24.16) : un fichier pour un autre logiciel, une image ou la 3D, même
  // composant dans le bureau et le navigateur (INV-2). Groupes, formats et réglages viennent du
  // cœur : un nouvel export apparaît sans toucher ce composant. `exporter` est fourni par la
  // coquille : dialog(), start(request), status(), cancel(), openPrint(), close().
  import { onMount, tick } from "svelte";
  import "./frame.css";
  import { buildRequest, initialValues, ready } from "./export.js";
  import { dismiss, focused, pressedOnce, takeFocus } from "./keyboard.js";
  import { createJob } from "./job.svelte.js";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import Done from "./Done.svelte";
  import JobState from "./JobState.svelte";
  import Options from "./Options.svelte";
  import SheetPicker from "./SheetPicker.svelte";

  let { exporter, t } = $props();

  const ICONS = { model: "roof", plan: "pencil", remarks: "comment", image: "camera", review: "eye", room: "scan", mesh: "cube", maquette: "layers" };
  // svelte-ignore state_referenced_locally
  const job = createJob(exporter, (key) => t(key));

  let dialog = $state(null);
  let selected = $state(null);
  let values = $state({});
  let checked = $state([]);
  let title = $state(null);
  let side = $state(null);

  let format = $derived(dialog?.formats.find((f) => f.id === selected) ?? null);
  let families = $derived(dialog?.groups.flatMap((g) => g.families) ?? []);
  let family = $derived(families.find((f) => f.formats.includes(selected)) ?? null);

  const formatOf = (id) => dialog.formats.find((f) => f.id === id);

  /** L'adresse du chantier part-elle avec la page à faire relire ? */
  let address = $derived(Boolean(format?.folder && dialog.sheets.some((s) => s.shows_address && checked.includes(s.sheet_id))));

  /** Usage choisi dans la liste : sur un écran étroit, ses réglages sont dessous. */
  async function pick(f) {
    if (f !== family) choose(f.formats[0]);
    await tick();
    if (side.offsetTop > side.previousElementSibling.offsetTop) side.scrollIntoView({ block: "start" });
  }

  async function cancel() {
    await job.cancel();
    await tick();
    title.focus();
  }

  async function again() {
    job.reset();
    await tick();
    title.focus();
  }

  function choose(id) {
    if (id === selected) return;
    selected = id;
    values = initialValues(formatOf(id));
    job.reset();
  }

  onMount(() => {
    takeFocus(title);
    (async () => {
      try {
        dialog = await exporter.dialog();
        checked = dialog.sheets.map((s) => s.sheet_id);
        const all = families.flatMap((f) => f.formats);
        const first = all.includes(dialog.format) ? dialog.format : all[0];
        if (first) choose(first);
      } catch (e) {
        job.fail(e);
      }
    })();
    return job.stop;
  });
</script>

<svelte:window onkeydown={(e) => dismiss(e, title, job.running, exporter.close)} />

<section class="export-window" data-export-dialog="export" aria-label={t("export-dialog-title")}>
  <header>
    <h1 tabindex="-1" bind:this={title}>{t("export-dialog-title")}</h1>
    {#if !job.written}
      <p>
        {t("export-dialog-subtitle")}
        {#if dialog?.can_print}
          <button type="button" data-action="to-print" disabled={job.running} onclick={() => exporter.openPrint()}>{t("export-dialog-to-print")}</button>
        {/if}
      </p>
    {/if}
  </header>
  {#if job.written}
    <Done path={job.written} {t} />
  {:else}
    <main>
      {#if format}
        <div class="columns">
          <nav aria-label={t("export-dialog-formats")}>
            {#each dialog.groups as g (g.id)}
              <h2>{g.name}</h2>
              {#each g.families as f (f.id)}
                <button type="button" data-family={f.id} aria-pressed={f === family} disabled={job.running} onclick={() => pick(f)}>
                  <Icon id={ICONS[f.id] ?? "export"} size={24} />
                  <span class="text"><b>{f.name}</b>{#if f.hint}<small>{f.hint}</small>{/if}</span>
                  <small class="ext">{f.extensions.join(" ") || t("export-dialog-web-page")}</small>
                </button>
              {/each}
            {/each}
          </nav>
          <div class="side" data-export-side bind:this={side}>
            <h2>{family.name}</h2>
            {#if family.detail}<p data-export-hint>{family.detail}</p>{/if}
            {#if family.formats.length > 1}
              <Segmented
                fill
                label={t("export-dialog-file-type")}
                items={family.formats.map((id) => ({ id, label: formatOf(id).name, attrs: { "data-format": id } }))}
                value={selected}
                disabled={job.running}
                pick={choose}
              />
            {/if}
            {#key selected}<Options {format} bind:values disabled={job.running} {t} />{/key}
            {#if format.sheets && dialog.sheets.length}
              <h3>{t("export-dialog-sheets")}</h3>
              <SheetPicker compact sheets={dialog.sheets} {checked} set={(ids) => (checked = ids)} disabled={job.running} label={t("export-dialog-sheets")} />
            {/if}
          </div>
        </div>
      {/if}
    </main>
    {#if job.running || job.error || job.notice}<div class="state"><JobState {job} {t} /></div>{/if}
    <!-- La page part chez quelqu'un d'autre : l'adresse du chantier se dit avant l'envoi, toujours à l'écran. -->
    {#if address}<p class="state" role="note" data-export-address>{t("export-dialog-address")}</p>{/if}
  {/if}
  <footer>
    {#if job.written}
      <button type="button" data-action="again" onclick={again}>{t("export-dialog-again")}</button>
      <button type="button" class="plain" data-action="close" onclick={(e) => pressedOnce(e) && exporter.close()}>{t("export-dialog-close")}</button>
    {:else}
      {#if job.running && job.status.cancellable}
        <button type="button" data-action="cancel-export" use:focused onclick={cancel}>{t("export-dialog-cancel")}</button>
      {:else}
        <button type="button" data-action="close" disabled={job.running} onclick={() => exporter.close()}>{t("export-dialog-cancel")}</button>
      {/if}
      <button
        type="button"
        class="primary"
        data-action="export"
        disabled={job.running || !ready(format, checked, dialog?.sheets ?? [], values)}
        onclick={() => job.start(buildRequest(format, values, checked))}
      >
        {t("export-dialog-export")}
      </button>
    {/if}
  </footer>
</section>

<style>
  .columns { display: flex; gap: 20px; }
  nav { flex: 1; min-width: 0; display: flex; flex-direction: column; margin-left: -12px; }
  nav h2 { margin: 10px 0 2px 12px; font-family: inherit; font-size: 0.929em; color: var(--muted); }
  nav h2:first-child { margin-top: 0; }
  nav button { gap: 11px; min-height: 46px; padding: 6px 12px; text-align: left; }
  nav button[aria-pressed="true"] { color: var(--ink); }
  .text { flex: 1; min-width: 0; }
  b, small { display: block; line-height: 1.3; }
  b { font-weight: 600; }
  small { font-size: 0.929em; color: var(--muted); }
  nav button[aria-pressed="true"] small { color: inherit; }
  .side { flex: none; width: 270px; align-self: flex-start; display: flex; flex-direction: column; gap: 14px; padding: 18px; box-sizing: border-box; border: 1px solid var(--line); border-radius: var(--radius-card); background: var(--surface-panel); }
  .side h2 { margin: 0; font-family: inherit; font-size: 1.143em; }
  .side h3 { margin: 0 0 -10px; font-size: inherit; font-weight: 600; }
  .side p { margin: -8px 0 0; color: var(--muted); }
  .state { margin: 0; padding: 8px 24px; }
  @media (max-width: 640px) {
    .columns { flex-direction: column; }
    .side { width: 100%; }
  }
</style>
