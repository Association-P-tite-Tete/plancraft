<script module>
  // Saisie en cours, gardée quand le volet se ferme : on va voir le plan, puis on revient au mur
  // commencé. Elle appartient au relevé `id`.
  const blank = () => ({ length: "", angle: "90", openings: [], photo: null });
  const draft = $state({ id: null, ...blank(), name: "", direction: "cw" });
</script>

<script>
  // Relevé guidé d'une pièce, mur après mur (S14.19) : croquis de progression en haut, grande
  // saisie de longueur, puis les actions sous le pouce. Tout passe par `survey.*` ; le relevé en
  // cours est dans le projet, l'écran le retrouve après une fermeture.
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import { PHOTO_TYPES, photoType, base64 } from "../panels/defects/defects.js";
  import { MAX_MM, SPOKEN_MS, TINY_MM, WIDTHS, arrow, bare, none, points, sketch, typed } from "./survey.js";

  /** `keep` garde le projet après chaque mesure et rend `false` s'il ne le peut pas ; `save` ouvre
   *  alors l'enregistrement. */
  let { doc, level, stamp = "", language = undefined, t, call, keep = async () => true, save = undefined, finished = () => {}, active = $bindable(false) } = $props();

  let surveys = $state([]);
  /** Relevé choisi quand plusieurs sont en cours. */
  let chosen = $state(null);
  let survey = $state(null);
  let error = $state(null);
  let busy = $state(false);
  let asking = $state(false);
  /** Longueurs de moins de 10 cm à confirmer avant d'ajouter le mur. */
  let tiny = $state(null);
  let kept = $state(true);
  /** Clavier complet, avec sa touche de dictée, au lieu du pavé numérique. */
  let speaking = $state(false);
  let read = $state(null);
  let field = $state();
  let picker = $state();

  let count = $derived(survey?.walls.length ?? 0);
  let drawing = $derived(sketch(survey));
  let closed = $derived(count > 2 && survey.closure_gap_mm <= survey.limit_mm);

  let reads = 0;
  async function load(asked) {
    const turn = ++reads;
    let found = null;
    let all = [];
    try {
      const out = asked ? await call("survey.list", { doc: asked }) : null;
      all = out?.surveys ?? [];
      found = all.find((s) => s.survey_id === chosen) ?? all[0] ?? null;
      if (found) found = { ...found, limit_mm: out.closure_limit_mm, unit: out.unit };
    } catch (e) {
      error = e?.message ?? String(e);
    }
    if (turn !== reads) return;
    surveys = all;
    survey = found;
    if (found && found.survey_id !== draft.id) {
      clear();
      draft.id = found.survey_id;
    } else if (found && draft.length) listen(false);
    active = Boolean(found);
  }
  // Un autre projet, une annulation ou un rétablissement changent le relevé en cours.
  $effect(() => {
    stamp;
    load(doc);
  });

  function clear() {
    clearTimeout(waiting);
    Object.assign(draft, blank());
    read = null;
    tiny = null;
  }

  function choose(id) {
    chosen = id;
    load(doc);
  }

  /** Une commande à la fois ; son refus s'affiche et la saisie reste. */
  async function act(work) {
    if (busy) return false;
    busy = true;
    error = null;
    try {
      await work();
      await load(doc);
      // Page rechargée ou téléphone éteint : le relevé reprend à la dernière mesure.
      keep().then((done) => (kept = done));
      return true;
    } catch (e) {
      error = e?.message ?? String(e);
      return false;
    } finally {
      busy = false;
    }
  }

  const interpret = (text) => call("survey.interpret", { doc, text, language });

  /** Longueur lue dans `text`, en mm. */
  async function mm(text) {
    const out = await interpret(String(text));
    if (out.length_mm === undefined) throw { message: t("survey-length-invalid") };
    if (out.length_mm > MAX_MM) throw { message: t("survey-length-long", { m: Math.round(out.length_mm / 1000) }) };
    return out.length_mm;
  }

  const start = () =>
    act(async () => {
      const out = await call("survey.start", { doc, level_id: level, room_name: draft.name || undefined, direction: draft.direction });
      chosen = out.survey_id;
      draft.name = "";
    }).then((ok) => ok && field?.focus());

  /** Ajoute le mur ; une longueur de moins de 10 cm, souvent une unité oubliée, se confirme. */
  function next(sure = false) {
    clearTimeout(waiting);
    let asked = null;
    return act(async () => {
      const input = { doc, survey_id: survey.survey_id, length_mm: await mm(draft.length), openings: [] };
      const sizes = [["survey-wall", input.length_mm]];
      if (count > 0) input.angle_deg = Number(String(draft.angle).replace(",", "."));
      for (const o of draft.openings) {
        const [offset_mm, width_mm] = [none(o.offset) ? 0 : await mm(o.offset), await mm(o.width)];
        input.openings.push({ kind: o.kind, offset_mm, width_mm });
        // Une ouverture tout près de l'angle est courante : sa distance ne se confirme pas.
        sizes.push(["survey-width", width_mm]);
      }
      asked = sizes.filter(([, v]) => v > 0 && v < TINY_MM).map(([key, v]) => ({ what: t(key, { n: count + 1 }), mm: round(v) }));
      if (asked.length && !sure) return;
      asked = null;
      if (draft.photo) input.photo_base64 = draft.photo.base64;
      await call("survey.measure", input);
      clear();
    }).then((ok) => {
      tiny = asked;
      if (ok && !tiny) field?.focus();
    });
  }

  const retake = () =>
    act(async () => {
      await call("survey.retake", { doc, survey_id: survey.survey_id });
      clear();
    }).then((ok) => ok && field?.focus());

  const finish = () =>
    act(async () => {
      const out = await call("survey.finish", { doc, survey_id: survey.survey_id });
      clear();
      finished(out);
    });

  function cancel() {
    if (count && !asking) return void (asking = true);
    asking = false;
    act(async () => {
      await call("survey.cancel", { doc, survey_id: survey.survey_id });
      clear();
    });
  }

  // La longueur lue s'affiche pendant la saisie ; un mot dicté (Valider, Reprendre) agit (REQ-09).
  // Le mot n'agit que le texte posé : « valide » peut être le début de « valider ».
  let turns = 0;
  let waiting;
  $effect(() => () => clearTimeout(waiting));
  async function listen(acting) {
    const [turn, text] = [++turns, draft.length];
    clearTimeout(waiting);
    const out = await interpret(text).catch(() => ({}));
    if (turn !== turns || text !== draft.length) return;
    read = out.length_mm ?? null;
    if (!acting || !out.action) return;
    clearTimeout(waiting);
    waiting = setTimeout(() => {
      if (text !== draft.length) return;
      if (out.action === "retake" && count) retake();
      else if (out.action === "accept" && read !== null) next();
    }, SPOKEN_MS);
  }

  /** Le pavé numérique n'a pas de touche de dictée : clavier complet à la demande. */
  function speak() {
    speaking = !speaking;
    field.inputMode = speaking ? "text" : "decimal";
    field.blur();
    field.focus();
  }

  const add = (kind) => draft.openings.push({ kind, offset: "", width: typed(WIDTHS[kind], survey.unit, language) });

  async function shoot(e) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = "";
    if (!file) return;
    const bytes = new Uint8Array(await file.arrayBuffer());
    if (!photoType(bytes)) return void (error = t("defect-photo-invalid"));
    draft.photo = { name: file.name, base64: base64(bytes) };
  }

  const keys = (e) => {
    if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      next();
    }
  };
  const round = (v) => Math.round(v);
  const focus = (el) => el.focus();
</script>

{#snippet unit(text)}
  <!-- Une unité tapée ou dictée remplace celle du champ. -->
  {#if bare(text)}<span class="unit" data-survey-unit>{t(`survey-unit-${survey.unit}`)}</span>{/if}
{/snippet}

{#snippet warnings()}
  {#if error}<p class="error" role="alert" data-survey-error>{error}</p>{/if}
  {#if !kept}
    <div class="ask" role="status" data-survey-not-kept>
      <p class="error">{t("survey-not-kept")}</p>
      {#if save}<button type="button" onclick={save}>{t("survey-save")}</button>{/if}
    </div>
  {/if}
{/snippet}

{#if !survey}
  <form class="start" aria-label={t("survey-new")} data-survey-new onsubmit={(e) => { e.preventDefault(); start(); }}>
    <p class="hint">{t("survey-new-hint")}</p>
    <label class="row"><span>{t("survey-room-name")}</span><input type="text" bind:value={draft.name} data-survey-name autocomplete="off" /></label>
    <div class="row">
      <span>{t("survey-direction")}</span>
      <Segmented label={t("survey-direction")} value={draft.direction} pick={(id) => (draft.direction = id)} items={["cw", "ccw"].map((id) => ({ id, label: t(`survey-direction-${id}`), attrs: { "data-survey-direction": id } }))} />
    </div>
    {@render warnings()}
    <div class="stuck"><button type="submit" class="main" data-survey-start disabled={busy || !doc || !level}>{t("survey-start")}</button></div>
  </form>
{:else}
  <div class="survey" data-survey={survey.survey_id}>
    {#if surveys.length > 1}
      <label class="row"><span>{t("survey-current")}</span>
        <select value={survey.survey_id} onchange={(e) => choose(e.currentTarget.value)} data-survey-choice>
          {#each surveys as s, i (s.survey_id)}<option value={s.survey_id}>{s.room_name ?? t("survey-unnamed", { n: i + 1 })}</option>{/each}
        </select>
      </label>
    {/if}
    <div class="sketch">
      {#if drawing}
        <svg viewBox={drawing.box.join(" ")} role="img" aria-label={t("survey-sketch", { count })} style:--w="{drawing.size * 0.022}px" data-survey-sketch>
          {#if drawing.back}<polyline class="back" points={points(drawing.back)} />{/if}
          {#each drawing.walls as w, i (i)}
            <polyline class="wall" class:current={w.current} points={points([w.a, w.b])} data-survey-wall={i} />
            {#each w.openings as o, k (k)}<polyline class="opening" class:window={o.kind === "window"} points={points([o.a, o.b])} data-survey-opening={o.kind} />{/each}
          {/each}
          <polyline class="arrow" points={points(arrow(drawing.walls.at(-1), drawing.size))} />
          <circle cx={drawing.start[0]} cy={drawing.start[1]} r={drawing.size * 0.025} />
        </svg>
      {:else}
        <p class="hint">{t("survey-new-hint")}</p>
      {/if}
      <p class="gap" class:closed role="status" data-survey-gap>
        {#if count}{t(closed ? "survey-gap-ok" : "survey-gap", { mm: round(survey.closure_gap_mm) })}{/if}
      </p>
    </div>

    {#if asking}
      <div class="ask" role="alertdialog" aria-label={t("survey-cancel")} data-survey-asking>
        <p>{t("survey-cancel-confirm", { count })}</p>
        <button type="button" class="main" onclick={() => (asking = false)}>{t("survey-cancel-no")}</button>
        <button type="button" data-survey-cancel-yes onclick={cancel}>{t("survey-cancel-yes")}</button>
      </div>
    {:else if tiny}
      <div class="ask" role="alertdialog" aria-label={t("survey-tiny")} data-survey-tiny>
        <p><strong>{t("survey-tiny")}</strong></p>
        {#each tiny as x, i (i)}<p>{t("survey-tiny-item", x)}</p>{/each}
        <button type="button" class="main" data-survey-tiny-no use:focus onclick={() => (tiny = null)}>{t("survey-tiny-no")}</button>
        <button type="button" data-survey-tiny-yes disabled={busy} onclick={() => next(true)}>{t("survey-tiny-yes")}</button>
      </div>
    {:else}
      <div class="entry">
        <label class="length">
          <span>{closed ? t("survey-length-closed") : t("survey-length", { n: count + 1 })}</span>
          <span class="with"><input type="text" inputmode={speaking ? "text" : "decimal"} enterkeyhint="next" autocomplete="off" placeholder={t("survey-length-placeholder")} bind:this={field} bind:value={draft.length} oninput={() => listen(true)} onkeydown={keys} data-survey-length />{@render unit(draft.length)}</span>
        </label>
        <button type="button" class="icon-only speak" aria-pressed={speaking} aria-label={t("survey-dictate")} title={t("survey-dictate")} data-survey-dictate onclick={speak}><Icon id="mic" size={20} /></button>
        {#if count && !closed}
          <label class="angle"><span>{t("survey-angle")}</span><input type="text" inputmode="decimal" bind:value={draft.angle} onkeydown={keys} data-survey-angle /></label>
        {/if}
      </div>
      <p class="read" data-survey-read>{read === null ? "" : t("survey-read", { mm: round(read) })}</p>
      {@render warnings()}
      {#each draft.openings as o, i (o)}
        <div class="opening-row" data-survey-row={o.kind}>
          <span>{t(`survey-${o.kind}`)}</span>
          <label><span>{t("survey-offset")}</span><span class="with"><input type="text" inputmode="decimal" placeholder="0" bind:value={o.offset} data-survey-offset />{@render unit(o.offset)}</span></label>
          <label><span>{t("survey-width")}</span><span class="with"><input type="text" inputmode="decimal" bind:value={o.width} data-survey-width />{@render unit(o.width)}</span></label>
          <button type="button" class="icon-only" aria-label={t("survey-remove", { what: t(`survey-${o.kind}`) })} onclick={() => draft.openings.splice(i, 1)}>×</button>
        </div>
      {/each}
      {#if draft.photo}
        <div class="opening-row" data-survey-photo-name>
          <span class="file">{draft.photo.name}</span>
          <button type="button" class="icon-only" aria-label={t("survey-remove", { what: t("survey-photo") })} onclick={() => (draft.photo = null)}>×</button>
        </div>
      {/if}
      <div class="buttons">
        <button type="button" data-survey-retake disabled={busy || !count} onclick={retake}>{t("survey-retake")}</button>
        {#if !closed}
        <button type="button" data-survey-add="door" onclick={() => add("door")}><Icon id="door" size={18} />{t("survey-door")}</button>
        <button type="button" data-survey-add="window" onclick={() => add("window")}><Icon id="window" size={18} />{t("survey-window")}</button>
        <button type="button" data-survey-photo onclick={() => picker.click()}><Icon id="camera" size={18} />{t("survey-photo")}</button>
        <input type="file" accept={PHOTO_TYPES.join(",")} capture="environment" hidden bind:this={picker} onchange={shoot} data-survey-file />
        {/if}
      </div>
      <!-- Toujours visible au bas du volet, même sur un petit téléphone. -->
      {#if !closed}
        <div class="stuck"><button type="button" class="main" data-survey-next disabled={busy || !draft.length.trim()} onclick={() => next()}>{t("survey-next")}</button></div>
      {/if}
      <div class="buttons end">
        <button type="button" data-survey-cancel onclick={cancel}>{t("survey-cancel")}</button>
        <button type="button" class:main={survey.can_finish} data-survey-finish disabled={busy || count < 3} onclick={finish}>{t("survey-finish")}</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .start, .survey { display: flex; flex-direction: column; gap: var(--space-s); padding: var(--space-s) var(--space-m); }
  .start { gap: var(--space-xs); padding-top: 0; }
  p { margin: 0; }
  .hint { color: var(--muted); }
  .row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--space-s); }
  .row input { flex: 1 1 10rem; min-width: 0; }
  button { min-height: 44px; border-radius: var(--radius-large); }
  input { min-height: 44px; }
  .main { justify-content: center; width: 100%; border-color: var(--ink); background: var(--ink); color: var(--surface-panel); font-weight: 600; }
  .stuck { position: sticky; bottom: 0; z-index: 1; padding-block: var(--space-xs); background: var(--surface-panel); }
  /* Téléphone couché : le bouton collé en bas couvrirait la saisie. */
  @media (max-height: 420px) { .stuck { position: static; } }
  .main:disabled { opacity: 0.45; }
  .sketch { display: flex; flex-direction: column; align-items: center; gap: var(--space-xs); }
  svg { width: 100%; height: clamp(90px, 22vh, 260px); }
  polyline { fill: none; stroke-linecap: round; stroke-linejoin: round; }
  .wall { stroke: var(--ink); stroke-width: var(--w); }
  .wall.current { stroke: var(--selection); }
  .opening { stroke: var(--surface-panel); stroke-width: calc(var(--w) * 0.55); stroke-linecap: butt; }
  .back { stroke: var(--muted); stroke-width: calc(var(--w) * 0.35); stroke-dasharray: var(--w); }
  .arrow { stroke: var(--selection); stroke-width: calc(var(--w) * 0.6); }
  circle { fill: var(--ink); }
  .gap { min-height: 1.3em; color: var(--muted); text-align: center; }
  .gap.closed { color: var(--ink); font-weight: 600; }
  .entry { display: flex; gap: var(--space-s); }
  .entry label { display: flex; flex-direction: column; gap: 2px; }
  .length { flex: 1 1 auto; min-width: 0; }
  .length input { width: 100%; min-height: 56px; font-size: 1.7rem; font-weight: 600; }
  .with { display: flex; align-items: center; gap: var(--space-xs); min-width: 0; }
  .with input { flex: 1 1 0; min-width: 0; }
  .unit { flex: none; color: var(--muted); font-weight: 600; }
  .length .unit { font-size: 1.3rem; }
  .speak { align-self: flex-end; min-height: 56px; }
  .speak[aria-pressed="true"] { border-color: var(--ink); background: var(--ink); color: var(--surface-panel); }
  select { min-height: 44px; flex: 1 1 10rem; min-width: 0; }
  .angle { flex: 0 0 5.2rem; justify-content: flex-end; }
  .angle input { width: 100%; min-height: 56px; font-size: 1.3rem; text-align: center; }
  .read { min-height: 1.3em; color: var(--muted); }
  .error { color: var(--warn); font-weight: 600; }
  .buttons { display: grid; grid-template-columns: repeat(auto-fit, minmax(5rem, 1fr)); gap: var(--space-s); }
  .buttons button { justify-content: center; }
  .opening-row { display: flex; align-items: flex-end; gap: var(--space-s); }
  .opening-row > span { align-self: center; min-width: 4rem; font-weight: 600; }
  .opening-row label { display: flex; flex: 1 1 0; flex-direction: column; min-width: 0; }
  .opening-row input { width: 100%; }
  .file { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .icon-only { flex: 0 0 44px; justify-content: center; }
  .ask { display: flex; flex-direction: column; gap: var(--space-s); }
</style>
