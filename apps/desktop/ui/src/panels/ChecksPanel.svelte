<script>
  // Panneau Conformité (S24.13, déclaré en S24.2) : résultats de `checks.run`, relancé au plus
  // une fois par seconde quand le projet change (REQ-12) ; aucun seuil ni calcul propre.
  import { onDestroy } from "svelte";
  import ChecksList from "../../../../shared/ui/checks/ChecksList.svelte";
  import RulesCoverage from "../../../../shared/ui/checks/RulesCoverage.svelte";
  import DecencyTab from "../../../../shared/ui/checks/DecencyTab.svelte";
  import Autoplace from "../../../../shared/ui/panels/elec/Autoplace.svelte";
  import { PLAN_VIEW, PROFILES, throttle, warningKey } from "../../../../shared/ui/checks/checks.js";
  import { api } from "../lib/api.js";

  let { state: app, t, run } = $props();

  let out = $state(null);
  let source = $state("");
  let explained = $state({});
  let error = $state(null);
  let tab = $state("checks");
  let decency = $state(null);
  let profile = $state("");
  let alive = true;
  onDestroy(() => (alive = false));

  async function load() {
    try {
      const r = await api.call("checks.run", {});
      const saved = await api.call("project.regulatory.get", {});
      if (alive) {
        out = r;
        profile = saved?.profile ?? "";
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

  // S05.4 : onglet du mode avancé, comme sa commande ; relu quand le projet change.
  let advanced = $derived(app.status.mode === "advanced");
  let current = $derived(advanced ? tab : "checks");
  async function loadDecency() {
    try {
      const r = await api.call("decency.check", {});
      if (alive) {
        decency = r;
        error = null;
      }
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }
  const requestDecency = throttle(loadDecency, 1000);
  $effect(() => {
    stamp;
    if (app.status.project && current === "decency") requestDecency();
  });

  let shown = $derived((out?.findings ?? []).filter((f) => !source || f.source === source));

  // S08.6 : des appareils manquent dans des pièces, ou rien n'est dessiné.
  const PLACEABLE = ["not-drawn", "sockets", "worktop-sockets", "lights", "controls"].map((k) => `elec-check-finding-${k}`);
  let incomplete = $derived(shown.some((f) => PLACEABLE.includes(f.message_key)));

  // Éléments restés dans un doublage : la même commande que l'avertissement propose, annulable.
  let offFace = $derived(shown.some((f) => f.message_key === "checks-lining-off-face"));

  // S18.9 : le profil choisit les règles appliquées ; le contrôle repart avec l'historique.
  const setProfile = (value) => run(api.call("project.regulatory.set", { profile: value || null }));

  // Aucune règle du pays n'a été comparée : l'avertissement en tête remplace « aucun point à
  // corriger », et les conseils du pack sans pays ne se lisent pas comme des règles.
  let warned = $derived(new Set((out?.warnings ?? []).map((w) => w.code)));
  let regulatory = $derived(!warned.has("no_regulatory_check"));
  let checked = $derived(regulatory && !warned.has("nothing_evaluated"));

  // REQ-09 : sélection, niveau des objets, cadrage (une catégorie que la vue ne cadre pas reste
  // sélectionnée).
  function pick(f) {
    if (!f.object_ids?.length) return;
    run(
      (async () => {
        const sel = await api.call("selection.set", { object_ids: f.object_ids });
        const level = f.level_id ?? sel?.selection?.[0]?.level_id;
        if (level && (app.levels?.roof?.shown || level !== app.status.level_id)) await api.setLevel(level);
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
  {#each out?.warnings ?? [] as w ((w.source ?? "") + w.code)}
    <p class="warning" role="status" data-checks-warning={w.code}>{t(warningKey(w), { jurisdiction: w.jurisdiction ?? "", edition: w.edition ?? "" })}</p>
  {/each}
  {#if advanced}
    <div class="tabs" role="tablist">
      <button type="button" role="tab" data-checks-tab="checks" aria-selected={current === "checks"} onclick={() => (tab = "checks")}>
        {t("panel-checks-tab")}
      </button>
      <button type="button" role="tab" data-checks-tab="decency" aria-selected={current === "decency"} onclick={() => (tab = "decency")}>
        {t("panel-decency-title")}
      </button>
    </div>
  {/if}
  {#if current === "decency"}
    <DecencyTab report={decency} lang={app.lang} {t} onPick={(id) => pick({ object_ids: [id] })} />
  {:else}
    <div class="filters">
      <label>
        {t("panel-checks-profile")}
        <select data-checks-profile value={profile} onchange={(e) => setProfile(e.currentTarget.value)}>
          <option value="">{t("profile-none")}</option>
          {#each PROFILES as p (p)}
            <option value={p}>{t(`profile-${p}`)}</option>
          {/each}
        </select>
      </label>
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
    {#each out?.failed_checks ?? [] as f}
      <p class="error" data-checks-failed={f.source}>{t("panel-checks-failed", { source: f.source, code: f.code })}</p>
    {/each}
    {#if incomplete}
      <div class="autoplace"><Autoplace {app} {t} /></div>
    {/if}
    {#if offFace}
      <div class="autoplace">
        <button type="button" data-lining-refit onclick={() => run(api.call("lining.refit", {}))}>{t("panel-checks-lining-refit")}</button>
      </div>
    {/if}
    <ChecksList findings={shown} {explained} lang={app.lang} {checked} {t} onPick={pick} onExplain={explain} />
    {#if out?.rules && (!source || source === "rules.check")}
      <RulesCoverage rules={out.rules} {regulatory} {explained} {t} onExplain={explain} />
    {/if}
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>

<style>
  .tabs { display: flex; gap: 6px; padding: 4px 6px; }
  .tabs button[aria-selected="true"] { background: var(--surface-pressed); border-color: var(--accent); }
  .filters { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 4px 6px; font-size: 0.75rem; }
  .filters label { display: inline-flex; gap: 4px; align-items: center; }
  .autoplace { padding: 4px 6px; }
  .warning { color: var(--warn); font-weight: 600; font-size: 0.75rem; margin: 6px 10px; }
</style>
