<script>
  // Plan par métier (S24.21) : un bouton par métier au-dessus du plan, « Tout » en tête. L'état
  // vient de `view.visibility.get`, chaque geste passe par `view.visibility.set`, le même chemin
  // pour le bureau et le navigateur.
  import Icon from "../Icon.svelte";
  import { tradeColor } from "../rail/rail.js";

  let { trades = [], disabled = false, t, call } = $props();

  /** Vue plan que règlent les boutons. */
  const PLAN = "plan";
  /** Métiers gardés avec celui qu'on isole (REQ-04). */
  const KEPT = ["structure", "rooms"];

  let all = $derived(trades.every((x) => x.visible));

  const show = (ids) => call("view.visibility.set", { view_id: PLAN, trades: ids });
  const name = (id) => t(`views-trade-${id.replaceAll("_", "-")}`);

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
  <button
    type="button"
    class="all"
    aria-pressed={all}
    title={t("views-trades-all-hint")}
    disabled={disabled || !trades.length}
    data-trade-all
    onclick={() => show(trades.map((x) => x.id))}
  >
    <Icon id="eye" size={16} />
    <span>{t("views-trades-all")}</span>
  </button>
  {#each trades as trade (trade.id)}
    <button
      type="button"
      class="one"
      aria-pressed={trade.visible}
      title={t("views-trades-hint")}
      style:--trade={tradeColor(trade.id)}
      {disabled}
      data-trade-toggle={trade.id}
      onclick={(e) => press(e, trade)}
      ondblclick={() => only(trade.id)}
    >
      <span class="dot" aria-hidden="true"></span>
      <span>{name(trade.id)}</span>
    </button>
  {/each}
</div>

<style>
  .tradefilter { display: flex; align-items: center; gap: 4px; min-height: 32px; padding: 2px 6px; border-bottom: 1px solid var(--line); overflow-x: auto; }
  button { display: inline-flex; align-items: center; gap: 6px; flex: none; min-height: 26px; padding: 0 10px; border: 1px solid var(--line); border-radius: 999px; background: transparent; color: var(--muted); white-space: nowrap; cursor: pointer; }
  button[aria-pressed="true"] { background: var(--paper); color: var(--ink); }
  .one[aria-pressed="true"] { border-color: var(--trade); }
  .all { padding: 0 8px; }
  .dot { width: 10px; height: 10px; box-sizing: border-box; border: 2px solid var(--trade); border-radius: 50%; }
  [aria-pressed="true"] > .dot { background: var(--trade); }
</style>
