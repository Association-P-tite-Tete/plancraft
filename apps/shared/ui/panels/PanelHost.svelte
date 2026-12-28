<script>
  // Hôte de panneaux (S24.2/REQ-08) : monte dans un emplacement (gauche, droite, bas) les
  // panneaux déclarés que la disposition y place. Chaque panneau a son onglet (nom traduit ;
  // l'onglet actif porte le bouton fermer, S24.25) ; le menu « Panneaux » rouvre un panneau fermé dans
  // cet emplacement. Ouvrir, fermer ou déplacer enregistre la disposition (`onLayout`, qui
  // appelle `ui.layout.set`, REQ-09). Seul le panneau de l'onglet actif est visible, sur toute la
  // hauteur ; les autres restent montés et gardent leur état (recherche, défilement).
  import Icon from "../Icon.svelte";
  import { loader } from "./registry.js";
  import { panelsOf, close, open, activate, showsInspector } from "./layout.js";

  /** `only` : un seul panneau, sans onglets ni disposition (volet du téléphone, S14.18). */
  let { place, panels = [], layout = null, state: app, t, run, onLayout = () => {}, only = null } = $props();

  let shown = $derived(only ? (panels ?? []).filter((p) => p.id === only) : panelsOf(place, panels, layout));
  let closed = $derived(
    (panels ?? []).filter((p) => !Object.values(layout?.slots ?? {}).some((ids) => ids.includes(p.id))),
  );
  // L'onglet enregistré peut être masqué (mode simple) : le premier visible prend sa place.
  let active = $derived((shown.find((p) => p.id === layout?.active?.[place]) ?? shown[0])?.id);
  let menu = $state(false);
  const tabId = (id) => `panel-tab-${place}-${id}`;
  const bodyId = (id) => `panel-body-${place}-${id}`;

  // Choisir un objet dans le plan montre ses propriétés, même depuis la Bibliothèque.
  let before = null;
  $effect(() => {
    const now = app;
    if (before !== now && showsInspector(before, now, active, shown)) pick("inspector");
    before = now;
  });

  // Échap ferme le menu, les flèches le parcourent (S14.14/REQ-01).
  function menuKeys(e) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (e.key === "Escape") {
      menu = false;
      e.currentTarget.parentElement?.querySelector("[data-panels-menu]")?.focus();
    } else if (step) {
      const items = [...e.currentTarget.querySelectorAll("button")];
      items[(items.indexOf(document.activeElement) + step + items.length) % items.length]?.focus();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }

  // Flèches, Début et Fin passent d'un onglet à l'autre (modèle « tabs » de l'ARIA).
  // Le départ est l'onglet qui a le clavier : l'onglet actif n'est à jour qu'une fois la
  // disposition enregistrée, et deux appuis rapides compteraient pour un.
  function tabKeys(e, from) {
    const i = shown.findIndex((p) => p.id === from);
    const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: shown.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    const id = shown[(to + shown.length) % shown.length].id;
    e.currentTarget.closest(".tabs").querySelector(`[data-panel-tab="${id}"] .pick`)?.focus();
    onLayout(activate(layout, place, id));
  }

  function pick(id) {
    if (id !== active) onLayout(activate(layout, place, id));
  }
</script>

<div class="host" data-slot={place}>
  {#if !only}
  <div class="tabs">
    <!-- Les boutons « fermer » ne sont pas des onglets : la liste ne possède que les onglets. -->
    {#if shown.length}
      <span role="tablist" aria-label={t("menu-view-panels")} aria-owns={shown.map((p) => tabId(p.id)).join(" ")}></span>
    {/if}
    {#each shown as p (p.id)}
      <span class="tab" class:shown={p.id === active} data-panel-tab={p.id}>
        <button type="button" class="pick" role="tab" id={tabId(p.id)} aria-selected={p.id === active} aria-controls={bodyId(p.id)} tabindex={p.id === active ? 0 : -1} onclick={() => pick(p.id)} onkeydown={(e) => tabKeys(e, p.id)} title={p.name}>
          <span>{p.name}</span>
        </button>
        {#if p.id === active}<button
          type="button"
          class="close"
          data-panel-close={p.id}
          aria-label={`${t("panel-close")} : ${p.name}`}
          onclick={() => onLayout(close(layout, p.id))}
        >
          <Icon id="close" size={12} />
        </button>{/if}
      </span>
    {/each}
    {#if closed.length}
      <span class="more">
        <button type="button" data-panels-menu aria-expanded={menu} aria-haspopup="menu" aria-label={t("menu-view-panels")} onclick={() => (menu = !menu)} title={t("menu-view-panels")}>
          <Icon id="plus" size={14} />
        </button>
        {#if menu}
          <span class="menu" role="menu" tabindex="-1" onkeydown={menuKeys}>
            {#each closed as p (p.id)}
              <button
                type="button"
                role="menuitem"
                data-panel-open={p.id}
                onclick={() => {
                  menu = false;
                  onLayout(open(layout, p.id, place));
                }}
              >
                <Icon id={p.icon} size={14} />
                {p.name}
              </button>
            {/each}
          </span>
        {/if}
      </span>
    {/if}
  </div>
  {/if}
  {#each shown as p (p.id)}
    {@const load = loader(p.component)}
    <div class="body {p.id}" role={only ? "region" : "tabpanel"} id={bodyId(p.id)} aria-labelledby={only ? undefined : tabId(p.id)} aria-label={only ? p.name : undefined} data-panel-id={p.id} data-active={p.id === active} hidden={p.id !== active}>
      {#if load}
        {#await load() then mod}
          <mod.default state={app} {t} {run} />
        {/await}
      {/if}
    </div>
  {/each}
  {#if !shown.length}
    <p class="empty">{t("panel-empty")}</p>
  {/if}
</div>

<style>
  .host { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  /* Le menu des panneaux se cale sur la barre, pas sur son bouton : il reste dans le panneau. */
  .tabs { position: relative; display: flex; flex-wrap: wrap; align-items: stretch; padding: 0 28px 0 var(--space-xs); border-bottom: 1px solid var(--line); }
  .tab { display: inline-flex; align-items: center; margin-bottom: -1px; border-bottom: 2px solid transparent; }
  .tab.shown { border-color: var(--ink); }
  .tab button { border: none; background: none; min-height: 42px; padding: var(--space-xs) 5px; display: inline-flex; align-items: center; color: var(--muted); font-weight: 500; }
  .tab .close { padding: 0; }
  .tab.shown .pick { color: var(--ink); font-weight: 600; }
  /* Cibles d'au moins 24 px (WCAG 2.2, 2.5.8). */
  .tab button, .more > button { min-width: 24px; justify-content: center; }
  /* Toujours en haut à droite, même quand les onglets passent sur deux lignes. */
  .more { position: absolute; top: 0; right: 2px; height: 42px; display: inline-flex; align-items: center; }
  .more > button { border: none; background: none; padding: 2px 4px; }
  .menu { position: absolute; z-index: 2; right: 0; top: 100%; display: flex; flex-direction: column; overflow: hidden; background: var(--surface-panel); border: 1px solid var(--line); border-radius: var(--radius-badge); }
  .menu button { border: none; background: none; text-align: left; padding: 4px 8px; display: inline-flex; gap: 6px; white-space: nowrap; }
  .body { flex: 1 1 auto; overflow: auto; min-height: 0; }
  .body[hidden] { display: none; }
  .body.journal, .body.outline { display: flex; flex-direction: column; }
  .body.journal[hidden], .body.outline[hidden] { display: none; }
  .empty { color: var(--muted); padding: 10px; }
</style>
