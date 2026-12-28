<script>
  // Panneau Métrés et estimation (S24.12, déclaré en S24.2) : aucun calcul propre, tout passe
  // par `ui_call`. Relu à chaque changement de l'historique (REQ-13).
  import WrittenFile from "../../../../shared/ui/export/WrittenFile.svelte";
  import TakeoffList from "../../../../shared/ui/takeoff/TakeoffList.svelte";
  import EstimateList from "../../../../shared/ui/takeoff/EstimateList.svelte";
  import { GROUPINGS, FORMATS, PLAN_VIEW, toFreeze, priceInput } from "../../../../shared/ui/takeoff/takeoff.js";
  import { api } from "../lib/api.js";

  let { state: app, t, run } = $props();

  let tab = $state("takeoff");
  let groupBy = $state("lot");
  let margin = $state("");
  let takeoff = $state(null);
  let estimate = $state(null);
  let names = $state({});
  let projectPrices = $state([]);
  let userPrices = $state([]);
  let confirming = $state(false);
  let format = $state("xlsx");
  let path = $state("");
  let notice = $state(null);
  /** Dernier tableau écrit. */
  let written = $state(null);
  let error = $state(null);

  let stamp = $derived(`${app.status.project}|${app.status.history_len}|${app.status.history_applied}`);
  let marginPct = $derived.by(() => {
    const n = Number(String(margin).replace(",", "."));
    return String(margin).trim() === "" || !Number.isFinite(n) ? null : n;
  });
  let pending = $derived(toFreeze(estimate));

  async function loadTakeoff(by, locale) {
    const [out, rooms, lots] = await Promise.all([
      api.call("takeoff.compute", { locale, ...(by ? { group_by: [by] } : {}) }),
      api.call("room.list", {}),
      api.call("lot.report", {}),
    ]);
    takeoff = out;
    names = {
      rooms: Object.fromEntries((rooms?.rooms ?? []).map((r) => [r.room_id, r.name])),
      lots: Object.fromEntries((lots?.lots ?? []).map((l) => [l.lot_id, l.name ? `${l.number} · ${l.name}` : l.number])),
    };
  }

  async function loadEstimate(m, locale) {
    const [out, project, user] = await Promise.all([
      api.call("estimate.build", { locale, ...(m === null ? {} : { margin_pct: m }) }),
      api.call("pricebook.list", { scope: "project" }),
      api.call("pricebook.list", { scope: "user" }),
    ]);
    estimate = out;
    projectPrices = project?.items ?? [];
    userPrices = user?.items ?? [];
  }

  async function guard(p) {
    try {
      await p;
      error = null;
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  // REQ-01, REQ-02, REQ-13 : relecture au changement de regroupement ou du projet.
  $effect(() => {
    stamp;
    if (app.status.project && tab === "takeoff") guard(loadTakeoff(groupBy, app.lang));
  });

  // REQ-03, REQ-04 : la marge saisie relit l'estimation, sans rien écrire dans le projet.
  $effect(() => {
    stamp;
    if (app.status.project && tab === "estimate") guard(loadEstimate(marginPct, app.lang));
  });

  // REQ-12 : objets de la ligne sélectionnés puis cadrés ; une catégorie que la vue ne sait pas
  // cadrer reste sélectionnée.
  function pick(ids) {
    if (!ids.length) return;
    run(
      (async () => {
        await api.call("selection.set", { object_ids: ids });
        try {
          await api.call("view.fit", { view_id: PLAN_VIEW, object_ids: ids });
        } catch {
          /* sélection gardée sans cadrage */
        }
      })(),
    );
  }

  // REQ-06 : prix utilisateur pour une ligne sans prix.
  function setPrice(line, unitPriceCents, vatRate) {
    run(api.call("pricebook.set", priceInput(line, unitPriceCents, vatRate)));
  }

  // REQ-07, REQ-08 : une seule opération, après confirmation.
  async function freeze() {
    confirming = false;
    await run(
      api.call("pricebook.freeze", {}).then((out) => {
        notice = t("panel-estimate-frozen-done", { count: out.frozen.length });
      }),
    );
  }

  // REQ-11 : export du tableau de l'onglet ouvert.
  async function exportTable() {
    const command = tab === "estimate" ? "estimate.export" : "takeoff.export";
    const target = path.trim() || `${tab === "estimate" ? "estimation" : "metres"}.${format}`;
    const input = { path: target, format };
    if (tab === "estimate" && marginPct !== null) input.margin_pct = marginPct;
    if (tab === "takeoff" && groupBy) input.group_by = [groupBy];
    written = null;
    await run(
      api.call(command, input).then((out) => {
        written = { path: out.path };
      }),
    );
  }
</script>

<section class="takeoff-panel" aria-label={t("panel-takeoff-name")}>
  <div class="bar">
    <div class="tabs" role="tablist">
      <button type="button" role="tab" data-takeoff-tab="takeoff" aria-selected={tab === "takeoff"} onclick={() => (tab = "takeoff")}>
        {t("panel-takeoff-tab")}
      </button>
      <button type="button" role="tab" data-takeoff-tab="estimate" aria-selected={tab === "estimate"} onclick={() => (tab = "estimate")}>
        {t("panel-estimate-title")}
      </button>
    </div>
    <span class="spacer"></span>
    <select data-export-format aria-label={t("panel-takeoff-format")} bind:value={format}>
      {#each FORMATS as f (f)}
        <option value={f}>{f.toUpperCase()}</option>
      {/each}
    </select>
    <input data-export-path aria-label={t("panel-takeoff-path")} placeholder={t("panel-takeoff-path")} bind:value={path} />
    <button type="button" data-export onclick={exportTable}>{t("panel-takeoff-export")}</button>
  </div>
  {#if tab === "takeoff"}
    <div class="filters">
      <label>
        {t("panel-takeoff-group-by")}
        <select data-takeoff-group-by bind:value={groupBy}>
          {#each GROUPINGS as g (g)}
            <option value={g}>{t(`panel-takeoff-by-${g}`)}</option>
          {/each}
        </select>
      </label>
    </div>
    <TakeoffList totals={takeoff?.totals ?? []} {names} lang={app.lang} {t} onPick={pick} />
  {:else}
    <div class="filters">
      <label>
        {t("panel-estimate-margin")} (%)
        <input data-margin bind:value={margin} inputmode="decimal" />
      </label>
      {#if confirming}
        <span class="confirm" data-freeze-confirm>
          {t("panel-estimate-freeze-confirm", { count: pending.length })}
          <button type="button" data-freeze-yes onclick={freeze}>{t("panel-estimate-freeze")}</button>
          <button type="button" data-freeze-no onclick={() => (confirming = false)}>{t("panel-estimate-cancel")}</button>
        </span>
      {:else}
        <button type="button" data-freeze disabled={!pending.length} onclick={() => (confirming = true)}>
          {t("panel-estimate-freeze")}
        </button>
      {/if}
    </div>
    <EstimateList {estimate} {projectPrices} {userPrices} lang={app.lang} {t} onPrice={setPrice} />
  {/if}
  {#if notice}
    <p class="notice" role="status">{notice}</p>
  {/if}
  {#if written}
    <div class="notice">{#key written}<WrittenFile path={written.path} {t} />{/key}</div>
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>

<style>
  [role="tab"][aria-selected="true"] { background: var(--surface-pressed); border-color: var(--accent); }
  .bar, .filters { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 4px 6px; }
  .tabs { display: flex; gap: 6px; }
  .filters label { display: inline-flex; gap: 4px; align-items: center; font-size: 0.75rem; }
  .filters input { width: 4em; }
  .bar input { width: 9em; }
  .spacer { flex: 1; }
  .notice { color: var(--muted); font-size: 0.75rem; margin: 2px 10px; }
</style>
