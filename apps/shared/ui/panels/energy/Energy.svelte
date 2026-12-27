<script>
  // Panneau Énergie (S24.20) : rapport thermique par paroi (REQ-09) et ventilation par pièce
  // (REQ-10), avec la règle et son statut (REQ-12) ; un clic sélectionne et cadre l'élément
  // (REQ-11). Les rapports sont relus quand le projet change, au plus une fois par seconde.
  import { onDestroy } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import { PLAN_VIEW, throttle } from "../../checks/checks.js";
  import Icon from "../../Icon.svelte";
  import VirtualList from "../../VirtualList.svelte";
  import { airRows, dashed, reportNotes, roomPlaces, textLines, thermalRows, unverified } from "./energy.js";

  let { state: app, t, run } = $props();

  let tab = $state("thermal");
  // Panneau étroit (rangé à droite) : le contrôle et sa règle passent sous les valeurs.
  let width = $state(0);
  let narrow = $derived(width > 0 && width < 640);
  let report = $state(null);
  let check = $state(null);
  let air = $state(null);
  let rooms = $state(null);
  let lots = $state([]);
  // Pourquoi les exigences ne sont pas comparées ; nul si elles le sont.
  let unchecked = $state(null);
  let error = $state(null);
  let alive = true;
  onDestroy(() => (alive = false));

  async function load() {
    try {
      const [r, a, list] = await Promise.all([
        api.call("thermal.report", {}),
        api.call("ventilation.check", {}),
        api.call("room.list", {}),
      ]);
      // Deux logements : le numéro du lot distingue leurs cuisines.
      const several = (a?.dwellings ?? []).length > 1;
      const parts = several ? ((await api.call("lot.report", {}))?.lots ?? []) : [];
      let c = null;
      let why = null;
      try {
        c = await api.call("thermal.check", {});
      } catch (e) {
        // Sans code postal du chantier ou sans règle du pays, le rapport reste lisible, sans les
        // exigences.
        if (["climate_zone_unknown", "rule_missing_for_country"].includes(e?.code)) why = e.message;
        else throw e;
      }
      if (!alive) return;
      report = r;
      air = a;
      rooms = list;
      lots = parts;
      check = c;
      unchecked = why;
      error = null;
    } catch (e) {
      if (alive) error = e?.message ?? String(e);
    }
  }
  const request = throttle(load, 1000);
  let stamp = $derived(`${app.status.project}|${app.status.history_len}|${app.status.history_applied}`);
  $effect(() => {
    stamp;
    if (app.status.project) request();
  });

  let names = $derived(roomPlaces(rooms, app.levels?.levels, lots, (number) => t("energy-lot", { number })));
  let rows = $derived(tab === "thermal" ? thermalRows(report, check, names) : airRows(air, names));
  // Règles lues sur une ligne ou à côté de la zone : leur statut n'a pas besoin d'une note.
  let shown = $derived(new Set([...rows.flatMap((r) => r.rule_ids), ...(tab === "thermal" && check?.zone_rule_id ? [check.zone_rule_id] : [])]));
  let notes = $derived(tab === "thermal" ? reportNotes(shown, report, check) : reportNotes(shown, air));
  let doubtful = $derived(unverified(check, air));
  // Sans règle du pays, donner un usage aux pièces ne changerait rien : la note dit la cause.
  let empty = $derived((tab === "thermal" ? report : air) && !rows.length && !notes.some((w) => w.code === "rule_missing_for_country"));

  /** Ce que dit le contrôle d'une ligne thermique : écarts, donnée à saisir, motifs, ou son état. */
  function says(r) {
    const parts = r.gaps.map(gapText);
    if (r.missing) parts.push(t(r.missing));
    if (r.reasons.length) {
      parts.push(t("energy-state-review", { reason: r.reasons.map((x) => t(`energy-reason-${dashed(x)}`)).join(" ; ") }));
    }
    // Mitoyen d'un bâtiment chauffé : aucune exigence ne le vise.
    if (r.state === "no_rule" && r.boundary === "heated_building") return t("energy-state-party-wall");
    return parts.join(" ") || (r.state === "none" ? "" : t(`energy-state-${dashed(r.state)}`));
  }
  const saysAir = (r) => (r.ok ? t("energy-state-ok") : r.gaps.map(gapText).join(" "));
  const labelOf = (r) => [r.label && t(r.label), r.room, r.boundary && t(`energy-boundary-${dashed(r.boundary)}`)].filter(Boolean).join(" · ");
  const badge = (id) => t(doubtful.has(id) ? "energy-rule-unverified" : "energy-rule-verified");

  // Le contrôle et sa règle passent à la ligne au lieu d'être coupés. Toutes les lignes ont la même
  // hauteur, celle de la plus longue.
  let rowHeight = $derived.by(() => {
    const free = Math.max(width - 20, 280);
    const [label, state] = narrow ? [Math.max(free - 198, free / 4), free - 16] : [(free - 186) / 3, ((free - 186) * 2) / 3 - 16];
    let lines = 1;
    for (const r of rows) {
      const rules = r.rule_ids.map((id) => `${id} ${badge(id)}`).join(" ");
      const text = `${tab === "thermal" ? says(r) : saysAir(r)} ${rules}`;
      const [a, b] = [textLines(labelOf(r), label), textLines(text, state)];
      lines = Math.max(lines, narrow ? a + b : Math.max(a, b));
    }
    return lines * 16 + 10;
  });

  // Flèches, Début et Fin passent d'un onglet à l'autre (modèle « tabs » de l'ARIA).
  const TABS = ["thermal", "ventilation"];
  function tabKey(e) {
    const i = TABS.indexOf(tab);
    const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: TABS.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    tab = TABS[(to + TABS.length) % TABS.length];
    e.currentTarget.parentElement.querySelector(`[data-energy-tab="${tab}"]`)?.focus();
  }
  // Nouvelle fonction à chaque relecture : la liste redemande ses lignes visibles.
  let fetch = $derived.by(() => {
    const all = rows;
    return (from, to) => all.slice(from, to);
  });

  const number = (v, digits) =>
    v === null || v === undefined
      ? "—"
      : v.toLocaleString(app.lang ?? "fr", { minimumFractionDigits: digits, maximumFractionDigits: digits });

  function pick(row) {
    run(
      (async () => {
        const sel = await api.call("selection.set", { object_ids: [row.pick] });
        const level = row.level_id ?? sel?.selection?.[0]?.level_id;
        if (level && (app.levels?.roof?.shown || level !== app.status.level_id)) await api.setLevel(level);
        try {
          await api.call("view.fit", { view_id: PLAN_VIEW, object_ids: [row.pick] });
        } catch {
          /* sélection gardée sans cadrage */
        }
      })(),
    );
  }

  const gapText = (f) =>
    t(`energy-gap-${dashed(f.key)}`, { found: number(f.found, 2), required: number(f.required, 2) });
</script>

{#snippet rule(ids)}
  {#each ids as id (id)}
    <span class="source">
      <code class="rule" data-energy-rule={id}>{id}</code>
      <em class="badge" class:unverified={doubtful.has(id)} data-energy-badge={doubtful.has(id) ? "unverified" : "verified"}>{badge(id)}</em>
    </span>
  {/each}
{/snippet}

<!-- Valeur d'une colonne, précédée de son titre pour un lecteur d'écran. -->
{#snippet title(key)}<span class="spoken">{t(key)}</span>{/snippet}

<section class="energy" class:narrow bind:clientWidth={width} aria-label={t("panel-energy-name")}>
  <div class="tabs">
    <div class="tablist" role="tablist" aria-label={t("panel-energy-name")}>
      {#each TABS as id (id)}
        <button type="button" role="tab" id="energy-tab-{id}" aria-controls="energy-panel" data-energy-tab={id} aria-selected={tab === id} tabindex={tab === id ? 0 : -1} onkeydown={tabKey} onclick={() => (tab = id)}>
          {t(`energy-tab-${id}`)}
        </button>
      {/each}
    </div>
    {#if tab === "thermal" && check}
      <span class="zone"><span data-energy-zone>{t("energy-zone", { zone: check.zone })}</span>{@render rule(check.zone_rule_id ? [check.zone_rule_id] : [])}</span>
    {/if}
  </div>
  <div class="panel" role="tabpanel" id="energy-panel" aria-labelledby="energy-tab-{tab}">
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if tab === "thermal" && unchecked}<p class="note" role="status" data-energy-no-zone>{t("energy-unchecked", { cause: unchecked })}</p>{/if}
  {#if empty}
    <p class="empty" data-energy-empty>{t(`energy-empty-${tab}`)}</p>
  {:else if rows.length}
    <div class="grid head {tab}" aria-hidden="true">
      {#if tab === "thermal"}
        <span>{t("energy-col-element")}</span><span class="num">{t("energy-col-area")}</span><span class="num">{t("energy-col-u")}</span><span>{t("energy-col-state")}</span>
      {:else}
        <span>{t("energy-col-room")}</span><span class="num">{t("energy-col-required")}</span><span class="num">{t("energy-col-provided")}</span><span>{t("energy-col-state")}</span>
      {/if}
    </div>
    <div class="list">
      <!-- Une liste par onglet : la même garderait un instant les lignes de l'autre tableau. -->
      {#key tab}
      <VirtualList total={rows.length} {rowHeight} {fetch}>
        {#snippet row(r)}
          <button type="button" class="grid {tab}" data-energy-row={r.id} title={t("energy-pick-hint")} onclick={() => pick(r)}>
            <span>{labelOf(r)}</span>
            {#if tab === "thermal"}
              <span class="num">{@render title("energy-col-area")}<span data-energy-area>{number(r.area_mm2 / 1e6, 2)}</span></span>
              <span class="num">{@render title("energy-col-u")}<span data-energy-u>{number(r.u, 2)}</span></span>
              <span class="state" data-energy-state={r.state}>
                {#if r.state === "gap"}<Icon id="alert" size={12} />{:else if r.state === "ok"}<Icon id="ok" size={12} />{/if}
                <span data-energy-says>{says(r)}</span>
                {@render rule(r.rule_ids)}
              </span>
            {:else}
              <span class="num">{@render title("energy-col-required")}<span data-energy-required>{number(r.required, 0)}</span></span>
              <span class="num">{@render title("energy-col-provided")}<span data-energy-provided>{number(r.provided, 0)}</span></span>
              <span class="state" data-energy-state={r.ok ? "ok" : "gap"}>
                <Icon id={r.ok ? "ok" : "alert"} size={12} />
                <span data-energy-says>{saysAir(r)}</span>
                {@render rule(r.rule_ids)}
              </span>
            {/if}
          </button>
        {/snippet}
      </VirtualList>
      {/key}
    </div>
  {/if}
  <!-- Ce que le contrôle n'a pas pu lire : sans ces lignes, « Conforme » tromperait. -->
  {#each notes as w (w.key)}
    <p class="note" data-energy-note={w.code}>{t(w.message_key, w.params)}</p>
  {/each}
  </div>
</section>

<style>
  .energy { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .panel { display: flex; flex-direction: column; flex: 1; min-height: 0; }
  .tabs { display: flex; flex-wrap: wrap; gap: 2px 6px; padding: 4px 6px; align-items: center; }
  .tablist { display: flex; gap: 6px; }
  .spoken { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .tabs button[aria-selected="true"] { background: var(--surface-pressed); border-color: var(--accent); }
  .zone { color: var(--muted); font-size: 0.846rem; margin-left: auto; padding-right: 6px; }
  .list { flex: 1; min-height: 120px; display: flex; }
  .grid { display: grid; grid-template-columns: minmax(0, 1fr) 6em 8em minmax(0, 2fr); gap: 8px; align-items: center; width: 100%; line-height: 16px; text-align: left; font-size: 0.846rem; }
  .head { padding: 2px 10px; color: var(--muted); border-bottom: 1px solid var(--line); }
  button.grid { border: none; background: none; padding: 0; min-height: 24px; }
  .grid > span { overflow-wrap: anywhere; white-space: normal; position: relative; }
  .narrow .grid { grid-template-columns: minmax(5em, 1fr) 7em 7em; row-gap: 0; }
  .narrow .head > span:last-child { display: none; }
  .narrow button.grid { padding: 0; align-content: center; border-bottom: 1px solid var(--line); height: 100%; }
  .narrow .state { grid-column: 1 / -1; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .state[data-energy-state="gap"] { color: var(--warn); }
  .state[data-energy-state="missing"], .state[data-energy-state="review"], .state[data-energy-state="existing"], .state[data-energy-state="no_rule"] { color: var(--muted); }
  .rule { margin-left: 4px; color: var(--muted); font-size: 0.769rem; }
  .badge { margin-left: 4px; color: var(--ok); font-size: 0.769rem; }
  .badge.unverified { color: var(--warn); }
  .error { color: var(--warn); margin: 4px 10px; }
  .note, .empty { color: var(--muted); margin: 4px 10px; font-size: 0.846rem; }
</style>
