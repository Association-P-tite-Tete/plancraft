<script>
  // Panneau Conformité (S24.13, déclaré en S24.2) : résultats de `checks.run`, relancé au plus
  // une fois par seconde quand le projet change (REQ-12) ; aucun seuil ni calcul propre.
  import { onDestroy } from "svelte";
  import ChecksList from "../../../../shared/ui/checks/ChecksList.svelte";
  import { PLAN_VIEW, throttle } from "../../../../shared/ui/checks/checks.js";
  import { api } from "../lib/api.js";

  let { state: app, t, run } = $props();

  let out = $state(null);
  let source = $state("");
  let explained = $state({});
  let error = $state(null);
  let alive = true;
  onDestroy(() => (alive = false));

  async function load() {
    try {
      const r = await api.call("checks.run", {});
      if (alive) {
        out = r;
        error = null;
      }
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
  const request = throttle(load, 1000);

  let stamp = $derived(`${app.status.project}|${app.status.history_len}|${app.status.history_applied}`);
  $effect(() => {
    stamp;
    if (app.status.project) request();
  });

  let shown = $derived((out?.findings ?? []).filter((f) => !source || f.source === source));

  // REQ-09 : sélection, niveau des objets, cadrage (une catégorie que la vue ne cadre pas reste
  // sélectionnée).
  function pick(f) {
    if (!f.object_ids?.length) return;
    run(
      (async () => {
        const sel = await api.call("selection.set", { object_ids: f.object_ids });
        const level = f.level_id ?? sel?.selection?.[0]?.level_id;
        if (level && level !== app.status.level_id) await api.setLevel(level);
        try {
          await api.call("view.fit", { view_id: PLAN_VIEW, object_ids: f.object_ids });
        } catch {
          /* sélection gardée sans cadrage */
        }
      })(),
    );
  }

  // REQ-10 : explication lue une fois par règle.
  async function explain(ruleId) {
    if (explained[ruleId]) return;
    try {
      explained[ruleId] = await api.call("rules.explain", { id: ruleId, language: app.lang });
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
</script>

<section class="checks-panel" aria-label={t("panel-checks-name")}>
  {#each out?.warnings ?? [] as w (w.code)}
    <p class="warning" role="status" data-checks-warning={w.code}>{t(`checks-${w.code.replaceAll("_", "-")}`, { jurisdiction: w.jurisdiction ?? "" })}</p>
  {/each}
  <div class="filters">
    <label>
      {t("panel-checks-source")}
      <select data-checks-source bind:value={source}>
        <option value="">{t("panel-checks-all")}</option>
        {#each out?.ran ?? [] as s (s)}
          <option value={s}>{t(`checks-source-${s.split(".")[0]}`)}</option>
        {/each}
      </select>
    </label>
  </div>
  {#each out?.failed_checks ?? [] as f (f.source)}
    <p class="error" data-checks-failed={f.source}>{t("panel-checks-failed", { source: f.source, code: f.code })}</p>
  {/each}
  <ChecksList findings={shown} {explained} {t} onPick={pick} onExplain={explain} />
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>

<style>
  .filters { display: flex; gap: 6px; align-items: center; padding: 4px 6px; font-size: 12px; }
  .filters label { display: inline-flex; gap: 4px; align-items: center; }
  .warning { color: var(--warn); font-weight: 600; font-size: 12px; margin: 6px 10px; }
</style>
