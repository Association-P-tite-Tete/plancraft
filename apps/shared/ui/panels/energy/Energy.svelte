<script>
  // Panneau Énergie (S24.20) : rapport thermique par paroi (REQ-09) et ventilation par pièce
  // (REQ-10), avec la règle et son statut (REQ-12) ; un clic sélectionne et cadre l'élément
  // (REQ-11). Les rapports sont relus quand le projet change, au plus une fois par seconde.
  import { onDestroy } from "svelte";
  import { api } from "../../../../desktop/ui/src/lib/api.js";
  import { PLAN_VIEW, throttle } from "../../checks/checks.js";
  import Icon from "../../Icon.svelte";
  import VirtualList from "../../VirtualList.svelte";
  import { airRows, dashed, reportNotes, roomNames, thermalRows, unverified } from "./energy.js";

  let { state: app, t, run } = $props();

  let tab = $state("thermal");
  // Panneau étroit (rangé à droite) : le contrôle et sa règle passent sous les valeurs.
  let width = $state(0);
  let narrow = $derived(width > 0 && width < 640);
  let report = $state(null);
  let check = $state(null);
  let air = $state(null);
  let names = $state({});
  // Pourquoi les exigences ne sont pas comparées ; nul si elles le sont.
  let unchecked = $state(null);
  let error = $state(null);
  let alive = true;
  onDestroy(() => (alive = false));

  async function load() {
    try {
      const [r, a, rooms] = await Promise.all([
        api.call("thermal.report", {}),
        api.call("ventilation.check", {}),
        api.call("room.list", {}),
      ]);
      let c = null;
      let why = null;
      try {
        c = await api.call("thermal.check", {});
      } catch (e) {
        // Sans code postal du chantier ou sans règle du pays, le rapport reste lisible, sans les
        // exigences.
        if (e?.code === "climate_zone_unknown") why = t("energy-no-zone");
        else if (e?.code === "rule_missing_for_country") why = e.message;
        else throw e;
      }
      if (!alive) return;
      report = r;
      air = a;
      names = roomNames(rooms);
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

  let rows = $derived(tab === "thermal" ? thermalRows(report, check, names) : airRows(air, names));
  let notes = $derived(tab === "thermal" ? reportNotes(report, check) : reportNotes(air));
  let doubtful = $derived(unverified(check, air));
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

{#snippet rule(row)}
  {#if row.rule_id}
    <code class="rule" data-energy-rule={row.rule_id}>{row.rule_id}</code>
    <em class="badge" class:unverified={doubtful.has(row.rule_id)} data-energy-badge={doubtful.has(row.rule_id) ? "unverified" : "verified"}>
      {t(doubtful.has(row.rule_id) ? "energy-rule-unverified" : "energy-rule-verified")}
    </em>
  {/if}
{/snippet}

<section class="energy" class:narrow bind:clientWidth={width} aria-label={t("panel-energy-name")}>
  <div class="tabs" role="tablist">
    {#each ["thermal", "ventilation"] as id (id)}
      <button type="button" role="tab" data-energy-tab={id} aria-selected={tab === id} onclick={() => (tab = id)}>
        {t(`energy-tab-${id}`)}
      </button>
    {/each}
    {#if tab === "thermal" && check}<span class="zone" data-energy-zone>{t("energy-zone", { zone: check.zone })}</span>{/if}
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if tab === "thermal" && unchecked}<p class="note" role="status" data-energy-no-zone>{unchecked}</p>{/if}
  {#if (tab === "thermal" ? report : air) && !rows.length}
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
      <VirtualList total={rows.length} rowHeight={narrow ? 78 : 26} {fetch}>
        {#snippet row(r)}
          <button type="button" class="grid {tab}" data-energy-row={r.id} title={t("energy-pick-hint")} onclick={() => pick(r)}>
            {#if tab === "thermal"}
              <span>{t(r.label)}{#if r.room}{" · "}{r.room}{/if}{#if r.boundary}{" · "}{t(`energy-boundary-${dashed(r.boundary)}`)}{/if}</span>
              <span class="num" data-energy-area>{number(r.area_mm2 / 1e6, 2)}</span>
              <span class="num" data-energy-u>{number(r.u, 2)}</span>
              <span class="state" data-energy-state={r.state}>
                {#if r.state === "gap"}<Icon id="alert" size={12} /><span class="gap">{r.gaps.map(gapText).join(" ")}</span>
                {:else if r.state !== "none"}{t(`energy-state-${r.state}`)}{/if}
                {@render rule(r)}
              </span>
            {:else}
              <span>{r.room}</span>
              <span class="num" data-energy-required>{number(r.required, 0)}</span>
              <span class="num" data-energy-provided>{number(r.provided, 0)}</span>
              <span class="state" data-energy-state={r.ok ? "ok" : "gap"}>
                {#if r.ok}<Icon id="ok" size={12} />{t("energy-state-ok")}
                {:else}<Icon id="alert" size={12} /><span class="gap">{r.gaps.map(gapText).join(" ")}</span>{/if}
                {@render rule(r)}
              </span>
            {/if}
          </button>
        {/snippet}
      </VirtualList>
    </div>
  {/if}
  <!-- Ce que le contrôle n'a pas pu lire : sans ces lignes, « Conforme » tromperait. -->
  {#each notes as w (w.key)}
    <p class="note" data-energy-note={w.code}>{t(w.message_key, w.params)}</p>
  {/each}
</section>

<style>
  .energy { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .tabs { display: flex; gap: 6px; padding: 4px 6px; align-items: center; }
  .tabs button[aria-selected="true"] { background: var(--surface-pressed); border-color: var(--accent); }
  .zone { color: var(--muted); font-size: 0.846rem; margin-left: auto; padding-right: 6px; }
  .list { flex: 1; min-height: 120px; display: flex; }
  .grid { display: grid; grid-template-columns: minmax(10em, 2fr) 5.5em 7em minmax(12em, 4fr); gap: 8px; align-items: center; width: 100%; text-align: left; font-size: 0.846rem; }
  .head { padding: 2px 10px; color: var(--muted); border-bottom: 1px solid var(--line); }
  button.grid { border: none; background: none; padding: 0; min-height: 24px; }
  .grid > span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .narrow .grid { grid-template-columns: minmax(5em, 1fr) 7em 7em; row-gap: 2px; }
  .narrow .head > span:last-child { display: none; }
  .narrow button.grid { padding: 4px 0; align-content: center; border-bottom: 1px solid var(--line); height: 100%; }
  .narrow .state { grid-column: 1 / -1; white-space: normal; }
  .narrow .rule { margin-left: 0; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .state[data-energy-state="gap"] { color: var(--warn); }
  .state[data-energy-state="missing"], .state[data-energy-state="review"] { color: var(--muted); }
  .rule { margin-left: 8px; color: var(--muted); font-size: 0.769rem; }
  .badge { margin-left: 4px; color: var(--ok); font-size: 0.769rem; }
  .badge.unverified { color: var(--warn); }
  .error { color: var(--warn); margin: 4px 10px; }
  .note, .empty { color: var(--muted); margin: 4px 10px; font-size: 0.846rem; }
</style>
