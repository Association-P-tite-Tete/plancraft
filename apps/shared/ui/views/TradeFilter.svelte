<script>
  // Plan par métier (S24.21) : un bouton par métier au-dessus du plan, « Tout » en tête. L'état
  // vient de `view.visibility.get`, chaque geste passe par `view.visibility.set`, le même chemin
  // pour le bureau et le navigateur.
  import Icon from "../Icon.svelte";
  import { tradeColor } from "../rail/rail.js";

  let { views = null, disabled = false, t, call } = $props();

  /** Vue plan que règlent les boutons. */
  const PLAN = "plan";
  /** Métiers gardés avec celui qu'on isole (REQ-04). */
  const KEPT = ["structure", "rooms"];
  /** Icônes du rail, montrées à la place des noms quand la place manque. */
  const ICONS = {
    structure: "metier-structure",
    rooms: "metier-rooms",
    electricity: "metier-outlet",
    water: "metier-drop",
    kitchen_bath: "metier-kitchen",
    dimensions: "metier-dims",
  };

  let trades = $derived(views?.trades ?? []);
  let hidden = $derived(views?.hidden ?? []);
  // Aucune moitié de la vue ne montre le plan : les boutons n'auraient pas d'effet. Le
  // navigateur dessine toujours le plan (`plan_only`).
  let idle = $derived(
    !!views?.active &&
      !views.plan_only &&
      ![views.active.left, views.split ? views.active.right : null].some(
        (id) => views.tabs?.find((x) => x.tab_id === id)?.kind === "plan",
      ),
  );
  let all = $derived(trades.every((x) => x.visible) && !hidden.length);

  const show = (ids) => call("view.visibility.set", { view_id: PLAN, trades: ids });
  const name = (id) => t(`views-trade-${id.replaceAll("_", "-")}`);
  // Le filtre Eau montre aussi le chauffage et la ventilation (S19.1) : son infobulle le dit.
  const about = (id) => (id === "water" ? t("views-trade-water-hint") : name(id));

  /** Tous les métiers, et les objets masqués un à un dans l'arbre (S24.22). */
  function everything() {
    const input = { view_id: PLAN, trades: trades.map((x) => x.id) };
    if (hidden.length) input.show = hidden;
    call("view.visibility.set", input);
  }

  function only(id) {
    show(trades.map((x) => x.id).filter((x) => x === id || KEPT.includes(x)));
  }

  function press(e, trade) {
    // Second clic d'un double-clic : `dblclick` isole le métier. Maj : même effet au clavier.
    if (e.detail > 1) return;
    if (e.shiftKey) only(trade.id);
    else show(trades.filter((x) => (x.id === trade.id ? !x.visible : x.visible)).map((x) => x.id));
  }
</script>

<div class="tradefilter" role="group" aria-label={t("views-trades")} data-trade-filter>
  <div class="row">
    <button
      type="button"
      class="all"
      aria-pressed={all}
      aria-label={t("views-trades-all")}
      title={idle ? t("views-trades-idle") : t("views-trades-all-hint")}
      disabled={disabled || idle || !trades.length}
      data-trade-all
      onclick={everything}
    >
      <Icon id="eye" size={16} />
      <span class="name">{t("views-trades-all")}</span>
    </button>
    {#each trades as trade (trade.id)}
      <button
        type="button"
        class="one"
        aria-pressed={trade.partial ? "mixed" : trade.visible}
        aria-label={name(trade.id)}
        title={idle ? t("views-trades-idle") : `${about(trade.id)}. ${t("views-trades-hint")}`}
        style:--trade={tradeColor(trade.id)}
        disabled={disabled || idle}
        data-trade-toggle={trade.id}
        onclick={(e) => press(e, trade)}
        ondblclick={() => only(trade.id)}
      >
        <span class="dot" aria-hidden="true"></span>
        <span class="icon" aria-hidden="true"><Icon id={ICONS[trade.id]} size={16} /></span>
        <span class="name">{name(trade.id)}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .tradefilter { container-type: inline-size; }
  .row { display: flex; margin: var(--space-s) var(--space-m); flex-wrap: wrap; align-items: center; gap: var(--space-xs); width: fit-content; max-width: 100%; padding: var(--space-xs); border: 1px solid var(--line); border-radius: var(--radius-card); background: var(--surface-panel); }
  button { display: inline-flex; align-items: center; gap: 6px; flex: none; min-height: 28px; padding: 0 var(--space-m); border: 0; border-radius: var(--radius-badge); background: transparent; color: var(--muted); font-weight: 500; white-space: nowrap; cursor: pointer; }
  button:hover { background: var(--surface-hover); }
  button[aria-pressed="true"] { color: var(--ink); }
  .one[aria-pressed="true"] { background: color-mix(in srgb, var(--trade) 13%, var(--surface-panel)); }
  /* Métier masqué dont un objet choisi dans l'arbre reste montré. */
  [aria-pressed="mixed"] > .dot { background: linear-gradient(135deg, var(--trade) 50%, transparent 50%); }
  .dot { width: 11px; height: 11px; box-sizing: border-box; border: 2px solid var(--trade); border-radius: var(--radius-small); }
  [aria-pressed="true"] > .dot { background: var(--trade); }
  .icon { display: none; }
  /* Place réduite : les icônes du rail, le nom reste lu par un lecteur d'écran et au survol. */
  @container (max-width: 620px) {
    .row { flex-wrap: nowrap; }
    button { position: relative; justify-content: center; flex: 1 1 24px; min-width: 24px; max-width: 34px; height: 30px; padding: 0; }
    .icon { display: inline-flex; }
    .name { display: none; }
    [aria-pressed="false"] > .icon { opacity: 0.5; }
    .dot { position: absolute; top: 1px; right: 1px; width: 8px; height: 8px; background: var(--surface-panel); }
  }
  /* Fenêtre du bureau à sa largeur minimale : 180 px pour la bande. */
  @container (max-width: 240px) {
    .row { gap: 0; margin: 0; padding: 0; border-width: 1px 0; border-radius: 0; max-width: none; width: auto; }
  }
</style>
