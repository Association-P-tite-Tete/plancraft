<script>
  // Panneau Terrain (S24.15) : adresse et parcelle du cadastre, nord, altitude, plan de masse,
  // soleil. Il n'a pas de logique propre (INV-1) : chaque action est une commande du registre
  // passée par `api.call` (ui_call), la même dans le bureau et dans le navigateur (INV-2).
  // La recherche du cadastre ne part qu'au clic (S14.2/REQ-04).
  import { onMount, untrack } from "svelte";
  import { api } from "../lib/api.js";
  import { FIRST_DAY, FIRST_SUN, LAST_DAY, formatArea, isDay, round2, results, northFromKey, northFromPointer } from "../../../../shared/ui/site/site.js";

  let { state: app, t, run } = $props();

  let site = $state(null);
  let query = $state("");
  let found = $state(null);
  let offline = $state(false);
  let buildings = $state(true);
  let error = $state(null);
  let north = $state(0);
  let ground = $state("");
  let plan = $state(null);
  let setbacks = $state(null);
  let lat = $state("");
  let lon = $state("");
  // Vides tant que le soleil n'est pas réglé, comme la bande de la vue 3D.
  let date = $state("");
  let time = $state("");
  let from = $state("08:00");
  let to = $state("20:00");
  let step = $state(60);
  let dir = $state("");
  // Tâche en cours : `{ command, percent, message }` (REQ-02, REQ-11).
  let task = $state(null);
  let cancelled = $state(false);
  let images = $state(null);
  let dragging = $state(false);
  // Document montré : ce qui dépend du projet repart de zéro quand il change.
  let shown = null;
  let reads = 0;
  // Valeurs enregistrées au dernier passage : un champ n'est réécrit que si la sienne change, une
  // saisie en cours survit donc aux autres modifications du projet.
  let saved = {};

  let open = $derived(Boolean(app.status.project));
  let parcel = $derived(site?.parcel ?? null);
  let plans = $derived(site?.plans ?? []);
  let activePlan = $derived(plans.find((p) => p.id === plan)?.id ?? plans[0]?.id ?? plan ?? null);

  function reset() {
    saved = {};
    date = time = "";
    plan = setbacks = images = found = error = null;
    offline = cancelled = false;
  }

  async function load() {
    const read = ++reads;
    if (shown !== (app.status.doc ?? null)) {
      shown = app.status.doc ?? null;
      reset();
    }
    if (!open) {
      site = null;
      return;
    }
    try {
      const next = await api.call("site.get");
      // Une lecture plus récente est partie : celle-ci peut venir d'un autre projet.
      if (read !== reads) return;
      site = next;
      const now = {
        north: site?.north_deg ?? 0,
        ground: site?.ground_ngf_m ?? "",
        lat: site?.location?.lat ?? "",
        lon: site?.location?.lon ?? "",
        sun: site?.sun?.datetime ?? "",
      };
      const changed = (k) => now[k] !== saved[k];
      if (changed("north")) north = now.north;
      if (changed("ground")) ground = now.ground;
      if (changed("lat") || changed("lon")) [lat, lon] = [now.lat, now.lon];
      if (changed("sun")) [date, time] = now.sun ? now.sun.slice(0, 16).split("T") : ["", ""];
      saved = now;
      // Plan annulé ou supprimé : ni « créé », ni retraits à coter dessus.
      if (plan && !site?.plans?.some((p) => p.id === plan)) plan = setbacks = null;
    } catch {
      if (read === reads) site = null;
    }
  }

  // Relecture après chaque changement du projet (historique) ou changement de document, et
  // seulement là : l'état de l'application est aussi rafraîchi à chaque mouvement du pointeur.
  let version = $derived(
    JSON.stringify([app.status.doc, app.status.project, app.status.history_len, app.status.history_applied]),
  );
  $effect(() => {
    void version;
    untrack(load);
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

  /** Commande longue, hors du fil de l'interface, avec progression et bouton Annuler. */
  const long = (command, args) => watch(command, (onstatus) => api.task(command, args, onstatus));

  /** Suit une tâche lancée ou reprise par `follow`. Si le projet change entre-temps, sa fin est
   *  une erreur muette : ni résultat ni message de l'ancien projet dans le nouveau. */
  async function watch(command, follow) {
    const doc = shown;
    error = null;
    offline = false;
    cancelled = false;
    task = { command, percent: 0, message: "" };
    try {
      const out = await follow((s) => (task = { command, percent: s.percent, message: s.message }));
      if (doc !== shown) throw { code: "document_changed" };
      return out;
    } catch (e) {
      if (doc !== shown) throw e;
      if (e?.code === "cadastre_unreachable") offline = true;
      else if (e?.code === "cancelled") cancelled = true;
      else if (command === "cadastre.search" && e?.code === "parcel_not_found") return { parcels: [] };
      else error = e?.message ?? String(e);
      throw e;
    } finally {
      task = null;
    }
  }

  // Panneau rouvert pendant une tâche : progression, bouton Annuler et résultat reviennent.
  onMount(async () => {
    try {
      const s = await api.taskStatus();
      if (s?.state !== "running" || task) return;
      const out = await watch(s.command, (onstatus) => api.followTask(s, onstatus));
      if (s.command === "cadastre.search") found = results(out);
      if (s.command === "sun.study") images = out.images;
    } catch {}
  });

  // REQ-01, REQ-03
  async function search(event) {
    event?.preventDefault();
    if (task || !query.trim()) return;
    found = null;
    try {
      found = results(await long("cadastre.search", { query: query.trim() }));
    } catch {}
  }

  // REQ-02, REQ-03
  async function importParcel(id) {
    try {
      const out = await long("site.parcel.import_cadastre", { parcel_id: id, buildings });
      found = null;
      await call("view.fit", { view_id: "plan", object_ids: [out.parcel_id] }).catch(() => {});
      await run(Promise.resolve());
    } catch {}
  }

  // REQ-05
  async function setNorth(angle) {
    const a = Number(angle);
    if (angle === "" || !Number.isFinite(a)) return;
    north = a;
    await call("site.set_north", { angle_deg: a }).catch(() => {});
  }

  // Boussole au clavier : l'angle tourne à chaque touche, il est enregistré au relâchement.
  function turn(event) {
    const next = northFromKey(north, event.key);
    if (next === null) return;
    event.preventDefault();
    north = next;
  }

  function release(event) {
    if (northFromKey(north, event.key) !== null) setNorth(north);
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
      await openPlan(plan);
    } catch {}
  }

  const openPlan = (id) => call("ui.views.open", { view: { kind: "site_plan", id } }).catch(() => {});

  // REQ-08
  async function dims() {
    if (!activePlan) return;
    try {
      setbacks = (await call("siteplan.setback_dims", { view_id: activePlan })).dimensions;
    } catch {}
  }

  // Champ vidé (`null` pour un champ numérique) : la valeur enregistrée revient, s'il y en a une.
  const empty = (v) => v === "" || v === null || v === undefined;

  async function setLocation() {
    // Valeur refusée puis corrigée : son message disparaît, même si rien n'est à enregistrer.
    error = null;
    if (empty(lat)) lat = saved.lat ?? "";
    if (empty(lon)) lon = saved.lon ?? "";
    if (empty(lat) || empty(lon) || (lat === saved.lat && lon === saved.lon)) return;
    const la = Number(lat);
    const lo = Number(lon);
    if (!Number.isFinite(la) || !Number.isFinite(lo)) return;
    // Un fuseau choisi à la main reste ; sinon il suit le lieu.
    const timezone = site?.timezone_manual ? { timezone: site.location.timezone } : {};
    await call("site.set_location", { lat: la, lon: lo, ...timezone }).catch(() => {});
  }

  // REQ-10 : l'écriture prévient la vue 3D, qui se redessine.
  async function setSun() {
    // Année en cours de frappe : rien à enregistrer encore.
    if (date && !isDay(date)) return;
    // Premier réglage : le champ laissé vide prend l'instant proposé par la vue 3D.
    if (!site?.sun && (date || time)) [date, time] = [date || FIRST_SUN[0], time || FIRST_SUN[1]];
    if (!date || !time) return;
    await call("sun.set", { datetime: `${date}T${time}` }).catch(() => {});
  }

  /** Champ quitté sur une date impossible (année 1850, frappe interrompue) : celle du projet revient. */
  function leaveDate() {
    if (date && !isDay(date)) date = site?.sun?.datetime.slice(0, 10) ?? "";
  }

  // REQ-11 : commande longue du registre (LONG_RUNNING côté MCP et CLI).
  async function study() {
    images = null;
    try {
      images = (await long("sun.study", { date, from, to, step_min: Number(step), dir })).images;
    } catch {}
  }
</script>

{#snippet busy(prefix)}
  {#if task?.command.startsWith(prefix)}
    <div class="busy" data-site-task={task.command}>
      <progress max="100" value={task.percent} aria-label={task.message || t("panel-site-name")}></progress>
      <span role="status">{task.message}</span>
      <button type="button" data-site-cancel onclick={() => api.cancelTask()}>{t("site-panel-cancel")}</button>
    </div>
  {/if}
{/snippet}

<section class="site" aria-label={t("panel-site-name")} data-site-panel>
  {#if !open}
    <p class="empty">{t("panel-empty")}</p>
  {:else}
    <form class="search" onsubmit={search}>
      <label>
        {t("site-panel-address")}
        <input type="search" data-site-query bind:value={query} placeholder={t("site-panel-address-hint")} />
      </label>
      <button type="submit" data-site-search disabled={!!task || !query.trim()}>{t("site-panel-search")}</button>
    </form>
    <p class="empty">{t("site-panel-privacy")}</p>
    {@render busy("cadastre.")}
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
              <button type="button" data-site-result={r.id} disabled={!!task} onclick={() => importParcel(r.id)}>
                <span class="ref">{r.section} {r.number}</span>
                <span class="addr">
                  {r.address ?? r.city ?? r.id}{#if r.distance_m != null}{" "}({t("site-panel-distance", { m: Math.round(r.distance_m) })}){/if}
                </span>
                {#if r.area_m2 != null}<span class="area">{formatArea(r.area_m2)} m²</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="empty">{t("site-panel-no-result")}</p>
      {/if}
    {/if}
    {@render busy("site.")}
    {#if cancelled}
      <p class="done" role="status" data-site-cancelled>{t("site-panel-cancelled")}</p>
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
        onkeydown={turn}
        onkeyup={release}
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
          onchange={(e) => {
            // Champ vidé : le nord enregistré revient, il ne passe pas à 0.
            if (e.currentTarget.value === "") e.currentTarget.value = round2(north);
            else setNorth(e.currentTarget.value);
          }}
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
    {#each plans as p (p.id)}
      <button type="button" class="open" data-site-plan-open={p.id} onclick={() => ((plan = p.id), openPlan(p.id))}>
        {t("site-panel-siteplan-open", { name: p.name })}
      </button>
    {/each}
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
      <label>{t("site-panel-date")} <input type="date" min={FIRST_DAY} max={LAST_DAY} class:blank={!date} data-site-date bind:value={date} onchange={setSun} onblur={leaveDate} /></label>
      <label>{t("site-panel-time")} <input type="time" class:blank={!time} data-site-time bind:value={time} onchange={setSun} /></label>
    </div>
    {#if !site?.sun}
      <p class="empty" data-site-sun-unset>{t("views-3d-sun-unset")}</p>
    {/if}
    {#if !app.views?.plan_only}
    <details class="study">
      <summary>{t("site-panel-study")}</summary>
      <div class="row">
        <label>{t("site-panel-from")} <input type="time" bind:value={from} /></label>
        <label>{t("site-panel-to")} <input type="time" bind:value={to} /></label>
        <label>{t("site-panel-step")} <input type="number" min="5" step="5" bind:value={step} /></label>
      </div>
      <p class="empty">{t("site-panel-study-hint")}</p>
      <label>{t("site-panel-dir")} <input type="text" data-site-dir bind:value={dir} /></label>
      <button type="button" data-site-study disabled={!!task || !dir.trim() || !isDay(date)} title={date ? undefined : t("views-3d-sun-unset")} onclick={study}>
        {t("site-panel-study-run")}
      </button>
      {@render busy("sun.")}
      {#if images}
        <p class="done" role="status" data-site-images>{t("site-panel-study-done", { count: images.length })}</p>
      {/if}
    </details>
    {/if}
  {/if}
  {#if error}
    <p class="error" role="alert" data-site-error>{error}</p>
  {/if}
</section>

<style>
  .site { padding: 6px 10px; display: flex; flex-direction: column; gap: 6px; }
  h3 { font-family: var(--font-title); font-size: 0.923rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); margin: 8px 0 2px; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 0.923rem; }
  .check { flex-direction: row; align-items: center; gap: 6px; }
  .search, .row { display: flex; gap: 6px; align-items: flex-end; flex-wrap: wrap; }
  .results { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .results button { width: 100%; display: grid; grid-template-columns: auto 1fr auto; gap: 6px; text-align: left; }
  .parcel { display: grid; grid-template-columns: auto 1fr; gap: 2px 8px; margin: 0; font-size: 0.923rem; }
  .parcel dd { margin: 0; }
  .north { display: flex; gap: 10px; align-items: center; }
  .north svg { cursor: grab; touch-action: none; color: var(--muted); }
  .busy { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .busy progress { flex: 1 1 6rem; min-width: 0; }
  .open { align-self: flex-start; }
  button { min-height: 24px; }
  .busy, .done, .empty { font-size: 0.923rem; color: var(--muted); }
  .error { color: var(--warn); font-size: 0.923rem; }
</style>
