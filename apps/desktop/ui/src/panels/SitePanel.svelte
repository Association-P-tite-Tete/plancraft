<script>
  // Panneau Terrain (S24.15) : adresse et parcelle du cadastre, nord, altitude, plan de masse,
  // soleil. Il n'a pas de logique propre (INV-1) : chaque action est une commande du registre
  // passée par `api.call` (ui_call), la même dans le bureau et dans le navigateur (INV-2).
  // La recherche du cadastre ne part qu'au clic (S14.2/REQ-04).
  import { api } from "../lib/api.js";
  import { formatArea, round2, results, northFromPointer } from "../../../../shared/ui/site/site.js";

  let { state: app, t, run } = $props();

  let site = $state(null);
  let query = $state("");
  let found = $state(null);
  let searching = $state(false);
  let offline = $state(false);
  let importing = $state(false);
  let buildings = $state(true);
  let error = $state(null);
  let north = $state(0);
  let ground = $state("");
  let plan = $state(null);
  let setbacks = $state(null);
  let lat = $state("");
  let lon = $state("");
  let date = $state("2026-06-21");
  let time = $state("12:00");
  let from = $state("08:00");
  let to = $state("20:00");
  let step = $state(60);
  let dir = $state("");
  let studying = $state(false);
  let images = $state(null);
  let dragging = $state(false);

  let open = $derived(Boolean(app.status.project));
  let parcel = $derived(site?.parcel ?? null);
  let activePlan = $derived(plan ?? site?.plans?.[0]?.id ?? null);

  async function load() {
    if (!open) {
      site = null;
      return;
    }
    try {
      site = await api.call("site.get");
      north = site?.north_deg ?? 0;
      ground = site?.ground_ngf_m ?? "";
      if (site?.location) {
        lat = site.location.lat;
        lon = site.location.lon;
      }
      if (site?.sun?.datetime) [date, time] = site.sun.datetime.slice(0, 16).split("T");
    } catch {
      site = null;
    }
  }

  // Relecture après chaque changement du projet (historique) ou changement de document.
  $effect(() => {
    void app.status.project;
    void app.status.history_len;
    void app.status.history_applied;
    load();
  });

  /** Appel d'une commande ; l'erreur traduite s'affiche en bas du panneau. */
  async function call(command, args) {
    error = null;
    try {
      return await api.call(command, args);
    } catch (e) {
      error = e?.message ?? String(e);
      throw e;
    }
  }

  // REQ-01, REQ-03
  async function search(event) {
    event?.preventDefault();
    if (!query.trim()) return;
    searching = true;
    offline = false;
    found = null;
    try {
      found = results(await call("cadastre.search", { query: query.trim() }));
    } catch (e) {
      if (e?.code === "cadastre_unreachable") offline = true;
    } finally {
      searching = false;
    }
  }

  // REQ-02, REQ-03
  async function importParcel(id) {
    importing = true;
    try {
      await call("site.parcel.import_cadastre", { parcel_id: id, buildings });
      found = null;
      await run(Promise.resolve());
    } catch (e) {
      if (e?.code === "cadastre_unreachable") offline = true;
    } finally {
      importing = false;
    }
  }

  // REQ-05
  async function setNorth(angle) {
    const a = Number(angle);
    if (!Number.isFinite(a)) return;
    north = a;
    await call("site.set_north", { angle_deg: a }).catch(() => {});
  }

  function rotate(event) {
    if (!dragging) return;
    north = northFromPointer(event.currentTarget.getBoundingClientRect(), event.clientX, event.clientY);
  }

  // REQ-06 : altitude saisie et montrée en mètres NGF (contrat de `site.set_altitude`).
  async function setAltitude() {
    const v = ground === "" || ground === null ? null : Number(ground);
    if (v !== null && !Number.isFinite(v)) return;
    await call("site.set_altitude", { ground_ngf_m: v }).catch(() => {});
  }

  // REQ-07
  async function createPlan() {
    try {
      const out = await call("siteplan.create", {});
      plan = out.view_id;
      setbacks = null;
    } catch {}
  }

  // REQ-08
  async function dims() {
    if (!activePlan) return;
    try {
      setbacks = (await call("siteplan.setback_dims", { view_id: activePlan })).dimensions;
    } catch {}
  }

  async function setLocation() {
    const la = Number(lat);
    const lo = Number(lon);
    if (!Number.isFinite(la) || !Number.isFinite(lo) || lat === "" || lon === "") return;
    await call("site.set_location", { lat: la, lon: lo }).catch(() => {});
  }

  // REQ-10 : l'écriture prévient la vue 3D, qui se redessine.
  async function setSun() {
    if (!date || !time) return;
    await call("sun.set", { datetime: `${date}T${time}` }).catch(() => {});
  }

  // REQ-11 : commande longue du registre (LONG_RUNNING côté MCP et CLI).
  async function study() {
    studying = true;
    images = null;
    try {
      images = (await call("sun.study", { date, from, to, step_min: Number(step), dir })).images;
    } catch {
    } finally {
      studying = false;
    }
  }
</script>

<section class="site" aria-label={t("panel-site-name")} data-site-panel>
  <h2>{t("panel-site-name")}</h2>
  {#if !open}
    <p class="empty">{t("panel-empty")}</p>
  {:else}
    <form class="search" onsubmit={search}>
      <label>
        {t("site-panel-address")}
        <input type="search" data-site-query bind:value={query} placeholder={t("site-panel-address-hint")} />
      </label>
      <button type="submit" data-site-search disabled={searching || !query.trim()}>{t("site-panel-search")}</button>
    </form>
    {#if searching}
      <p class="busy" role="status">{t("site-panel-searching")}</p>
    {/if}
    {#if offline}
      <div class="offline" role="alert" data-site-offline>
        <p>{t("site-panel-offline")}</p>
        <button type="button" data-site-manual onclick={() => run(api.setTool("site-parcel"))}>
          {t("site-panel-manual")}
        </button>
      </div>
    {/if}
    {#if found}
      {#if found.length}
        <label class="check">
          <input type="checkbox" bind:checked={buildings} data-site-buildings />
          {t("site-panel-buildings")}
        </label>
        <ul class="results" data-site-results>
          {#each found as r (r.id)}
            <li>
              <button type="button" data-site-result={r.id} disabled={importing} onclick={() => importParcel(r.id)}>
                <span class="ref">{r.section} {r.number}</span>
                <span class="addr">{r.address ?? r.city ?? r.id}</span>
                {#if r.area_m2 != null}<span class="area">{formatArea(r.area_m2)} m²</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="empty">{t("site-panel-no-result")}</p>
      {/if}
    {/if}
    {#if importing}
      <p class="busy" role="status" data-site-importing>
        <progress></progress>
        {t("site-panel-importing")}
      </p>
    {/if}

    <h3>{t("site-panel-parcel")}</h3>
    {#if parcel}
      <dl class="parcel" data-site-parcel>
        <dt>{t("site-panel-reference")}</dt>
        <dd data-site-reference>{parcel.source?.reference ?? t("site-panel-manual-outline")}</dd>
        <dt>{t("site-panel-area")}</dt>
        <dd data-site-area>{formatArea(parcel.source?.contenance_m2 ?? parcel.area_m2)} m²</dd>
        <dt>{t("site-panel-vintage")}</dt>
        <dd data-site-vintage>{parcel.source?.vintage ?? "—"}</dd>
      </dl>
    {:else}
      <p class="empty">{t("site-panel-no-parcel")}</p>
    {/if}

    <h3>{t("site-panel-orientation")}</h3>
    <div class="north">
      <svg
        viewBox="-20 -20 40 40"
        width="56"
        height="56"
        role="slider"
        tabindex="0"
        aria-label={t("site-north")}
        aria-valuemin="0"
        aria-valuemax="360"
        aria-valuenow={round2(north)}
        data-site-compass
        onpointerdown={(e) => {
          dragging = true;
          e.currentTarget.setPointerCapture?.(e.pointerId);
          rotate(e);
        }}
        onpointermove={rotate}
        onpointerup={() => {
          if (dragging) setNorth(north);
          dragging = false;
        }}
      >
        <circle r="18" fill="none" stroke="currentColor" stroke-width="1" />
        <g transform={`rotate(${north})`}>
          <path d="M0 -16L5 6L0 2L-5 6Z" fill="var(--trade-site)" />
        </g>
      </svg>
      <label>
        {t("site-north")} (°)
        <input
          type="number"
          step="0.1"
          min="0"
          max="360"
          data-site-north
          value={round2(north)}
          onchange={(e) => setNorth(e.currentTarget.value)}
        />
      </label>
    </div>
    <label>
      {t("site-altitude-ground")}
      <input type="number" step="0.01" data-site-altitude bind:value={ground} onchange={setAltitude} />
    </label>

    <h3>{t("site-panel-siteplan")}</h3>
    <div class="row">
      <button
        type="button"
        data-site-plan
        disabled={!parcel}
        title={parcel ? t("site-panel-siteplan-create") : t("site-panel-needs-parcel")}
        onclick={createPlan}
      >
        {t("site-panel-siteplan-create")}
      </button>
      <button
        type="button"
        data-site-setbacks
        disabled={!parcel || !activePlan}
        title={parcel ? t("site-panel-setbacks") : t("site-panel-needs-parcel")}
        onclick={dims}
      >
        {t("site-panel-setbacks")}
      </button>
    </div>
    {#if plan}
      <p class="done" role="status" data-site-plan-created>{t("site-panel-siteplan-created")}</p>
    {/if}
    {#if setbacks}
      <p class="done" role="status">{t("site-panel-setbacks-done", { count: setbacks.length })}</p>
    {/if}

    <h3>{t("site-panel-sun")}</h3>
    <div class="row">
      <label>{t("site-panel-lat")} <input type="number" step="0.0001" data-site-lat bind:value={lat} onchange={setLocation} /></label>
      <label>{t("site-panel-lon")} <input type="number" step="0.0001" data-site-lon bind:value={lon} onchange={setLocation} /></label>
    </div>
    <div class="row">
      <label>{t("site-panel-date")} <input type="date" data-site-date bind:value={date} onchange={setSun} /></label>
      <label>{t("site-panel-time")} <input type="time" data-site-time bind:value={time} onchange={setSun} /></label>
    </div>
    <details class="study">
      <summary>{t("site-panel-study")}</summary>
      <div class="row">
        <label>{t("site-panel-from")} <input type="time" bind:value={from} /></label>
        <label>{t("site-panel-to")} <input type="time" bind:value={to} /></label>
        <label>{t("site-panel-step")} <input type="number" min="5" step="5" bind:value={step} /></label>
      </div>
      <label>{t("site-panel-dir")} <input type="text" data-site-dir bind:value={dir} /></label>
      <button type="button" data-site-study disabled={studying || !dir.trim()} onclick={study}>
        {t("site-panel-study-run")}
      </button>
      {#if studying}
        <p class="busy" role="status"><progress></progress> {t("site-panel-study-running")}</p>
      {/if}
      {#if images}
        <p class="done" role="status" data-site-images>{t("site-panel-study-done", { count: images.length })}</p>
      {/if}
    </details>
  {/if}
  {#if error}
    <p class="error" role="alert" data-site-error>{error}</p>
  {/if}
</section>

<style>
  .site { padding: 6px 10px; display: flex; flex-direction: column; gap: 6px; }
  h3 { font-family: var(--font-title); font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); margin: 8px 0 2px; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 12px; }
  .check { flex-direction: row; align-items: center; gap: 6px; }
  .search, .row { display: flex; gap: 6px; align-items: flex-end; flex-wrap: wrap; }
  .results { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .results button { width: 100%; display: grid; grid-template-columns: auto 1fr auto; gap: 6px; text-align: left; }
  .parcel { display: grid; grid-template-columns: auto 1fr; gap: 2px 8px; margin: 0; font-size: 12px; }
  .parcel dd { margin: 0; }
  .north { display: flex; gap: 10px; align-items: center; }
  .north svg { cursor: grab; touch-action: none; color: var(--muted); }
  .busy, .done, .empty { font-size: 12px; color: var(--muted); }
  .error { color: var(--danger, var(--ink)); font-size: 12px; }
</style>
