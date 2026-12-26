<script>
  // Soleil de la vue 3D (S24.24/REQ-06 à REQ-08), sous la vue : date, heure au curseur, ombres.
  // Glisser montre l'heure sans l'écrire (`view.3d.mode`, `sun_preview`) ; relâcher l'enregistre
  // une fois (`sun.set`, annulable). Sans lieu connu, un bouton mène au panneau Terrain.
  import { latest } from "./latest.js";

  let { view = null, idle = false, t, call, locate = () => {} } = $props();

  /** Instant montré avant tout réglage : midi au solstice d'été. */
  const DEFAULT = `${new Date().getFullYear()}-06-21T12:00`;
  const STEP_MIN = 5;

  let moving = $state(null);
  let kept = $derived((view?.sun_preview ?? view?.sun ?? DEFAULT).slice(0, 16));
  let date = $derived(kept.slice(0, 10));
  let minutes = $derived(moving ?? Number(kept.slice(11, 13)) * 60 + Number(kept.slice(14, 16)));

  const two = (n) => String(n).padStart(2, "0");
  const at = (day, m) => `${day}T${two(Math.floor(m / 60))}:${two(m % 60)}`;
  let clock = $derived(at(date, minutes).slice(11));

  const preview = latest((input) => call("view.3d.mode", input));

  function slide(e) {
    moving = Number(e.currentTarget.value);
    preview({ view_id: view.view_id, sun_preview: at(date, moving) });
  }

  /** Enregistre puis quitte l'aperçu, qui montre déjà la même heure. */
  async function keep(day, m) {
    await preview({});
    await call("sun.set", { datetime: at(day, m) });
    await preview({ view_id: view.view_id, sun_preview: null });
    moving = null;
  }
</script>

{#if view}
  <div class="sun" role="group" aria-label={t("views-3d-sun")} data-sun-bar>
    <span class="title">{t("views-3d-sun")}</span>
    {#if view.located}
      <input
        type="date"
        value={date}
        disabled={idle}
        aria-label={t("views-3d-sun-date")}
        data-sun-date
        onchange={(e) => e.currentTarget.value && keep(e.currentTarget.value, minutes)}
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
        aria-valuetext={clock}
        data-sun-time
        oninput={slide}
        onchange={(e) => keep(date, Number(e.currentTarget.value))}
      />
      <span class="clock" data-sun-clock>{clock}</span>
    {:else}
      <span class="missing">{t("views-3d-sun-missing")}</span>
      <button type="button" class="locate" data-sun-locate onclick={locate}>{t("views-3d-sun-locate")}</button>
    {/if}
    <button
      type="button"
      class="shadows"
      role="switch"
      aria-checked={view.shadows}
      disabled={idle}
      data-sun-shadows
      onclick={() => call("view.3d.mode", { view_id: view.view_id, shadows: !view.shadows })}
    >
      <span>{t("views-3d-shadows")}</span>
      <span class="track" aria-hidden="true"><span class="knob"></span></span>
    </button>
  </div>
{/if}

<style>
  .sun { display: flex; align-items: center; gap: var(--space-m); height: 44px; box-sizing: border-box; padding: 0 var(--space-l); overflow-x: auto; white-space: nowrap; background: var(--surface-panel); border-bottom: 1px solid var(--line); }
  .title { font-weight: 600; }
  .hours { flex: 1 1 200px; min-width: 100px; }
  .clock { min-width: 3.2em; font-variant-numeric: tabular-nums; }
  .missing { color: var(--muted); }
  button { display: inline-flex; align-items: center; gap: var(--space-s); flex: none; min-height: 28px; white-space: nowrap; }
  .locate { border: 1px solid var(--line); background: var(--surface-field); }
  .shadows { margin-left: auto; border: 0; background: transparent; }
  .track { width: 32px; height: 18px; box-sizing: border-box; padding: 2px; border-radius: var(--radius-round); background: var(--muted); }
  .knob { display: block; width: 14px; height: 14px; border-radius: var(--radius-round); background: var(--surface-panel); }
  [aria-checked="true"] > .track { background: var(--ink); }
  [aria-checked="true"] .knob { margin-left: auto; }
</style>
