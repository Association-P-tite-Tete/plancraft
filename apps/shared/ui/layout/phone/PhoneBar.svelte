<script>
  // Barre du bas du téléphone (S14.18) : actions sous le pouce (Outils, Panneaux, Demander,
  // Annuler, Menu), puis les quatre destinations (REQ-02). Demander : un appui ouvre la saisie,
  // un appui long la dictée (REQ-05).
  import Icon from "../../Icon.svelte";
  import { PLACES, placeOf } from "./phone.js";

  let { sheet = null, disabled = false, t, open, ask, undo } = $props();
  const HOLD_MS = 500;
  let timer;
  let held = false;
  function press() {
    held = false;
    clearTimeout(timer);
    timer = setTimeout(() => {
      held = true;
      ask(true);
    }, HOLD_MS);
  }
  const lift = () => clearTimeout(timer);
  function click() {
    lift();
    // Le relâchement d'un appui long fait aussi un clic : la dictée est déjà ouverte.
    if (!held) ask(false);
    held = false;
  }
</script>

<div class="phonebar">
  {#if !sheet}
    <div class="actions" role="toolbar" aria-label={t("nav-actions")}>
      <button type="button" data-phone="tools" {disabled} onclick={() => open("tools")}><Icon id="pencil" size={20} /><span>{t("nav-tools")}</span></button>
      <button type="button" class="icon-only" data-phone="panels" {disabled} aria-label={t("menu-view-panels")} title={t("menu-view-panels")} onclick={() => open("panels")}><Icon id="sliders" size={20} /></button>
      <button
        type="button"
        class="ask"
        data-phone="ask"
        title={t("nav-ask-hint")}
        {disabled}
        onpointerdown={press}
        onpointerup={lift}
        onpointerleave={lift}
        onpointercancel={lift}
        oncontextmenu={(e) => e.preventDefault()}
        onclick={click}
      ><Icon id="mic" size={20} /><span>{t("commandbar-ask")}</span></button>
      <button type="button" class="icon-only" data-phone="undo" {disabled} aria-label={t("menu-edit-undo")} title={t("menu-edit-undo")} onclick={undo}><Icon id="undo" size={20} /></button>
      <button type="button" class="icon-only" data-phone="menu" aria-label={t("nav-menu")} title={t("nav-menu")} onclick={() => open("menu")}><Icon id="menu" size={20} /></button>
    </div>
  {/if}
  <nav aria-label={t("nav-label")}>
    {#each PLACES as p (p.id)}
      <button type="button" data-nav={p.id} aria-current={placeOf(sheet) === p.id ? "page" : undefined} disabled={disabled && p.sheet !== null} onclick={() => open(p.sheet)}>
        <Icon id={p.icon} size={22} />
        <span>{t(`nav-${p.id}`)}</span>
      </button>
    {/each}
  </nav>
</div>

<style>
  .phonebar { display: flex; flex-direction: column; background: var(--surface-panel); border-top: 1px solid var(--line); }
  .actions { display: flex; gap: var(--space-s); padding: var(--space-xs) var(--space-s) 0; }
  /* Texte agrandi (S14.14) : il grandit tant que la barre tient sur la largeur. */
  .actions span { font-size: min(1em, 4.2vw); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .actions button { flex: 0 1 auto; gap: var(--space-s); justify-content: center; border-radius: var(--radius-large); -webkit-touch-callout: none; user-select: none; }
  .actions .icon-only { flex: 0 0 44px; padding: 0; }
  .actions .ask { flex: 1 1 0; min-width: 0; background: var(--ink); color: var(--surface-panel); font-weight: 600; touch-action: manipulation; }
  .ask :global(.icon) { color: inherit; }
  nav { display: flex; }
  nav span { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  nav button { display: flex; flex: 1 1 0; flex-direction: column; align-items: center; justify-content: center; gap: 1px; min-width: 0; min-height: 50px; padding: var(--space-xs) 0; border: 0; border-radius: 0; background: none; color: var(--muted); font-size: min(0.923rem, 4.2vw); }
  nav button[aria-current] { color: var(--ink); font-weight: 600; box-shadow: inset 0 2px 0 var(--ink); }
  /* Écran étroit : le mot suffit, l'icône prendrait sa place. */
  @media (max-width: 360px) {
    .actions { gap: var(--space-xs); }
    .actions button:not(.icon-only) { padding-inline: 6px; }
    .actions button:not(.icon-only) :global(.icon) { display: none; }
  }
  /* Couché, la hauteur manque : actions et destinations sur une ligne, à la même marge des deux
     côtés. Sans celle de droite, l'arrondi des largeurs sort la dernière destination de l'écran. */
  @media (orientation: landscape) and (min-width: 560px) and (max-height: 600px) {
    .phonebar { flex-direction: row; align-items: center; padding-right: var(--space-s); }
    .actions { flex: 1 1 55%; padding-block: 2px; }
    nav { flex: 1 1 45%; }
  }
</style>
