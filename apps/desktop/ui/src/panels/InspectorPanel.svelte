<script>
  // Panneau Inspecteur (S14.1, déclaré en S24.2) : propriétés de la sélection et « Remplacer
  // partout » (S14.6), motif des faces (S06.9).
  import Inspector from "../Inspector.svelte";
  import FaceTextures from "../../../../shared/ui/panels/materials/FaceTextures.svelte";
  import RoofTypes from "../../../../shared/ui/roof/RoofTypes.svelte";
  import { barValues, drawn, pictured } from "../../../../shared/ui/roof/roof.js";
  import { api } from "../lib/api.js";
  import ReplaceAll from "../ReplaceAll.svelte";
  import { noticeLines } from "../../../../shared/ui/levels/levels.js";
  let { state: app, t, run } = $props();
  let bar = $derived(app.status.command_bar);
  let form = $derived(app.inspector);
  let rest = $derived(form && { ...form, fields: form.fields.filter((f) => !pictured(form.command).includes(f.name)) });
  let notice = $derived(app.levels?.roof?.notices?.find((n) => n.selected));
  // Explication du toit choisi, au-dessus de ses réglages.
  let lines = $derived(noticeLines(notice));
  // Fenêtres que cache le toit choisi (S15.15) : la montrer la sélectionne à son niveau.
  let hidden = $derived(notice?.hidden_openings ?? []);
  async function showOpening(o) {
    await api.call("selection.set", { object_ids: [o.opening_id], mode: "replace" });
    await api.setLevel(o.level_id);
  }
  let choices = $derived(app.levels?.roof?.choices ?? []);
</script>

<section class="inspector" aria-label={t("inspector-title")}>
  <h2>{t("inspector-title")}</h2>
  {#each lines as key (key)}
    <p class="notice" data-roof-notice={key}>{t(key)}</p>
  {/each}
  {#each hidden as o (o.opening_id)}
    <button type="button" data-hidden-opening={o.opening_id} onclick={() => run(showOpening(o))}>{t("levels-notice-hidden-opening", { width: o.width_mm, height: o.height_mm, level: o.level_name })}</button>
  {/each}
  {#each choices as c (c.key)}
    <!-- Autre emprise possible pour le toit choisi (#726). -->
    <p class="notice" data-roof-choice={c.key}>
      {t(`levels-choice-roof-${c.key}`)}
      <button type="button" onclick={() => run(api.call("roof.update", { roof_id: c.roof_id, wall_ids: c.wall_ids }))}>{t(`levels-choice-roof-${c.key}-action`)}</button>
    </p>
  {/each}
  {#if app.levels?.roof?.undrawn}
    <!-- Ouverture sortie de son pan : pourquoi ses réglages sont refusés, et comment la ramener. -->
    <p class="notice" data-undrawn={app.levels.roof.undrawn}>{t(`levels-undrawn-${app.levels.roof.undrawn}`)}</p>
  {/if}
  {#if form && app.selection_count > 1}
    <p class="notice" data-first-only>{t("inspector-first-only")}</p>
  {/if}
  {#if drawn(bar)}
    <!-- Outil Lucarne ou Fenêtre de toit actif (S15.10) : ce que posera le prochain clic. -->
    {#key bar.command}
      <RoofTypes command={bar.command} values={barValues(bar)} call={api.call} {t} set={(name, value) => run(api.setToolParam(name, value))} />
    {/key}
  {:else if drawn(form)}
    <!-- Lucarne ou fenêtre de toit choisie (S15.10/REQ-08) : les mêmes dessins changent son type. -->
    {#key form.object_id}
      <RoofTypes command={form.command} values={barValues(form)} call={api.call} {t} set={(name, value) => run(api.setProperty(name, value))} />
    {/key}
  {/if}
  {#if app.inspector || !(lines.length || choices.length)}
    <Inspector form={rest} selected={app.selection_count} phases={app.status.phases} lang={app.lang} {t} {run} />
  {/if}
  {#if app.inspector?.object_id && app.selection_count === 1}
    <FaceTextures call={api.call} {t} objectId={app.inspector.object_id} mode={app.status.mode} stamp={app} />
  {/if}
  <ReplaceAll options={app.replace} {t} {run} />
</section>

<style>
  .notice { margin: 0 0 8px; padding: 6px 8px; border-left: 3px solid var(--warn); background: var(--paper); }
</style>
