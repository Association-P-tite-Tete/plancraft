<script>
  // Soleil de la vue 3D (S24.24/REQ-06 à REQ-08), sous la vue : date, heure au curseur, ombres.
  // Régler montre l'instant sans l'écrire (`view.3d.mode`, `sun_preview`) ; finir le geste
  // (`sun_preview: null`) le fait écrire une fois par le cœur (`sun.rs`, annulable) : curseur
  // relâché, champ quitté, Entrée, ou un court silence au clavier. Annuler, enregistrer ou ouvrir
  // un autre projet l'écrit aussi, sans attendre. Sans lieu connu, un bouton mène au Terrain.
  import { onDestroy } from "svelte";
  import { latest } from "./latest.js";

  let { doc = undefined, view = null, idle = false, t, call, locate = () => {} } = $props();

  /** Instant montré avant tout réglage : midi au solstice d'été. */
  const DEFAULT = `${new Date().getFullYear()}-06-21T12:00`;
  const STEP_MIN = 5;
  /** Silence au clavier qui vaut fin du geste, en ms. */
  const QUIET_MS = 800;
  /** Une année se tape chiffre à chiffre : 0002 n'est pas encore une date, 20260 n'en est plus. */
  const FIRST_DAY = "1900-01-01";
  const LAST_DAY = "2199-12-31";

  /** Instant réglé et pas encore enregistré ; `null` : aucun geste en cours. */
  let moving = $state(null);
  let saved = $derived((view?.sun ?? DEFAULT).slice(0, 16));
  let shown = $derived(moving ?? (view?.sun_preview ?? saved).slice(0, 16));
  /** Ni réglé ni en cours de réglage : la vue garde sa lumière par défaut. */
  let unset = $derived(!view?.sun && !view?.sun_preview && moving === null);
  let date = $derived(shown.slice(0, 10));
  let clock = $derived(shown.slice(11));
  let minutes = $derived(Number(clock.slice(0, 2)) * 60 + Number(clock.slice(3)));

  const two = (n) => String(n).padStart(2, "0");
  const at = (day, m) => `${day}T${two(Math.floor(m / 60))}:${two(m % 60)}`;

  const preview = latest((input) => call("view.3d.mode", input));
  /** Projet et vue du geste : gardés, l'onglet 3D peut se fermer avant la fin. */
  let target = null;
  let held = false;
  let timer = null;
  let finishing = null;

  function change(instant) {
    target = { doc, view_id: view.view_id };
    moving = instant;
    preview({ ...target, sun_preview: instant });
    clearTimeout(timer);
    if (!held) timer = setTimeout(finish, QUIET_MS);
  }

  /** Fin du geste : quitter l'aperçu fait écrire l'instant par le cœur. */
  async function finish() {
    clearTimeout(timer);
    held = false;
    const instant = moving;
    if (instant === null || finishing === instant) return;
    finishing = instant;
    try {
      // Le dernier pas d'abord : fondu avec la fin, il ne serait pas écrit.
      await preview({});
      if (moving === instant) await preview({ ...target, sun_preview: null });
    } finally {
      finishing = null;
      // Un autre geste a commencé entre-temps : son aperçu reste.
      if (moving === instant) moving = null;
    }
  }

  function pickDay(e) {
    const day = e.currentTarget.value;
    if (day.length === FIRST_DAY.length && day >= FIRST_DAY && day <= LAST_DAY && (unset || day !== date)) change(at(day, minutes));
  }

  // Onglet 3D fermé pendant un geste.
  $effect(() => {
    if (!view) finish();
  });
  // Autre document : le cœur a déjà écrit l'instant dans le sien.
  onDestroy(() => clearTimeout(timer));
</script>

<!-- Le curseur se relâche souvent hors de sa bande. -->
<svelte:window onpointerup={() => held && finish()} onpointercancel={() => held && finish()} />

{#if view}
  <div class="sunband">
  <div class="sun" role="group" aria-label={t("views-3d-sun")} data-sun-bar>
    <span class="title">{t("views-3d-sun")}</span>
    {#if view.located}
      <input
        type="date"
        value={unset ? "" : date}
        min={FIRST_DAY}
        max={LAST_DAY}
        disabled={idle}
        aria-label={t("views-3d-sun-date")}
        data-sun-date
        oninput={pickDay}
        onblur={finish}
        onkeydown={(e) => e.key === "Enter" && finish()}
      />
      <input
        type="range"
        class="hours"
        min="0"
        max={24 * 60 - STEP_MIN}
        step={STEP_MIN}
        value={minutes}
        disabled={idle}
        aria-label={t("views-3d-sun-time")}
        aria-valuetext={unset ? t("views-3d-sun-unset") : clock}
        data-sun-time
        onpointerdown={() => (held = true)}
        oninput={(e) => change(at(date, Number(e.currentTarget.value)))}
        onblur={finish}
        onkeydown={(e) => e.key === "Enter" && finish()}
      />
      <span class="clock" class:unset title={unset ? t("views-3d-sun-unset") : undefined} data-sun-clock>{unset ? "--:--" : clock}</span>
    {:else}
      <span class="missing">{t("views-3d-sun-missing")}</span>
      <button type="button" class="locate" data-sun-locate onclick={locate}>{t("views-3d-sun-locate")}</button>
    {/if}
    <button
      type="button"
      class="shadows"
      role="switch"
      aria-checked={view.shadows}
      aria-label={t("views-3d-shadows")}
      title={t("views-3d-shadows")}
      disabled={idle}
      data-sun-shadows
      onclick={() => call("view.3d.mode", { view_id: view.view_id, shadows: !view.shadows })}
    >
      <span class="name">{t("views-3d-shadows")}</span>
      <span class="track" aria-hidden="true"><span class="knob"></span></span>
    </button>
  </div>
  </div>
{/if}

<style>
  .sunband { container-type: inline-size; }
  .sun { display: flex; align-items: center; gap: var(--space-m); height: 44px; box-sizing: border-box; padding: 0 var(--space-l); overflow-x: auto; white-space: nowrap; background: var(--surface-panel); border-bottom: 1px solid var(--line); }
  .title { font-weight: 600; }
  /* Vide, le champ garde sa place : WebKit le réduirait sinon de moitié. */
  [data-sun-date] { flex: none; min-width: 8.5em; }
  .hours { flex: 1 1 200px; min-width: 100px; }
  .clock { min-width: 3.2em; font-variant-numeric: tabular-nums; }
  .missing, .unset { color: var(--muted); }
  button { display: inline-flex; align-items: center; gap: var(--space-s); flex: none; min-height: 28px; white-space: nowrap; }
  .locate { border: 1px solid var(--line); background: var(--surface-field); }
  .shadows { margin-left: auto; border: 0; background: transparent; }
  .track { width: 32px; height: 18px; box-sizing: border-box; padding: 2px; border-radius: var(--radius-round); background: var(--muted); }
  .knob { display: block; width: 14px; height: 14px; border-radius: var(--radius-round); background: var(--surface-panel); }
  [aria-checked="true"] > .track { background: var(--ink); }
  [aria-checked="true"] .knob { margin-left: auto; }
  /* Petite fenêtre, vue partagée : deux lignes, le curseur sur toute la largeur. */
  @container (max-width: 480px) {
    .sun { flex-wrap: wrap; align-content: center; gap: 0 var(--space-s); padding: 0 var(--space-m); overflow: hidden; font-size: 12px; }
    .title, .missing { display: none; }
    [data-sun-date] { width: 7em; min-width: 0; height: 20px; padding: 0 2px; }
    [data-sun-date]::-webkit-calendar-picker-indicator { display: none; }
    .hours { order: 1; flex: 1 0 100%; height: 20px; margin: 0; }
    button { min-height: 20px; padding: 0 2px; }
    .locate { min-height: 28px; padding: 0 var(--space-s); }
  }
  @container (max-width: 230px) {
    .sun { gap: 0 var(--space-xs); }
    [data-sun-date] { width: 6.4em; }
    .clock { min-width: 0; }
    .shadows .name { display: none; }
  }
</style>
