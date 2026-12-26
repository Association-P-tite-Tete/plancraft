<script>
  // Outils de la vue 3D (S24.24), à la place des filtres du plan : toit, niveaux, coupe, visite,
  // matières, image HD, et « Tout » pour revenir à la maison entière. L'état vient de
  // `view.3d.get`, chaque geste passe par `view.3d.mode`. Niveaux et coupe ouvrent leurs réglages
  // dans la même bande : au bureau, rien ne peut dépasser sur la vue.
  import { tick } from "svelte";
  import Icon from "../Icon.svelte";
  import { latest } from "./latest.js";

  let {
    view = null,
    levels = [],
    /** Le navigateur ne dessine pas la 3D : les outils se voient, sans effet possible. */
    idle = false,
    disabled = false,
    t,
    call,
    materials = () => {},
    image = () => {},
    /** Entrée en visite : l'hôte donne le clavier à la vue. */
    walked = () => {},
  } = $props();

  /** Réglage ouvert dans la bande : `null`, `levels` ou `cut`. */
  let open = $state(null);
  /** Hauteur en cours de glisser ; `null` : celle de la vue. */
  let moving = $state(null);

  let row = $state();
  let off = $derived(disabled || idle || !view);
  let shown = $derived(view?.visible_levels ?? null);
  let cut = $derived(view?.cut_height_mm ?? null);
  let walking = $derived(view?.mode === "walk");
  let range = $derived(view?.height_range ?? [0, 2700]);
  let whole = $derived((view?.show_roof ?? true) && !shown && cut === null && !walking);

  const send = latest((input) => call("view.3d.mode", input));
  const set = (input) => send({ view_id: view.view_id, ...input });
  const isShown = (id) => !shown || shown.includes(id);

  /** Ouvre (`levels`, `cut`) ou ferme (`null`) un réglage : le bouton pressé disparaît, le foyer
   *  du clavier passe au premier réglage, ou revient au bouton d'origine. */
  async function show(next) {
    const from = open;
    open = next;
    await tick();
    const to = next ? "[data-view3d-level], [data-view3d-cut]" : `[data-view3d-tool="${from}"]`;
    row?.querySelector(to)?.focus();
  }

  function toggleLevel(id) {
    const all = levels.map((l) => l.level_id);
    const next = all.filter((x) => (x === id ? !isShown(x) : isShown(x)));
    set({ visible_levels: next.length === all.length ? null : next });
  }

  function toggleCut() {
    if (cut !== null) {
      moving = null;
      set({ cut_height_mm: null });
      show(null);
      return;
    }
    show("cut");
    // Départ utile : 1,20 m au-dessus du plus haut niveau montré, hauteur de coupe habituelle.
    const seen = levels.filter((l) => isShown(l.level_id));
    const top = Math.max(range[0], ...seen.map((l) => l.elevation ?? 0));
    set({ cut_height_mm: Math.min(top + 1200, range[1]) });
  }

  function toggleWalk() {
    set({ mode: walking ? "orbit" : "walk" });
    if (!walking) walked();
  }

  function slide(e) {
    moving = Number(e.currentTarget.value);
    set({ cut_height_mm: moving });
  }

  /** « Étage + 1,20 m » : hauteur dite depuis le niveau coupé. */
  function height(z) {
    const under = levels.filter((l) => (l.elevation ?? 0) <= z).sort((a, b) => b.elevation - a.elevation)[0];
    const m = ((z - (under?.elevation ?? 0)) / 1000).toLocaleString(document.documentElement.lang || undefined, {
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    });
    return under ? t("views-3d-cut-at", { level: under.name, height: m }) : `${m} m`;
  }

  function everything() {
    open = null;
    moving = null;
    set({ mode: "orbit", show_roof: true, visible_levels: null, cut_height_mm: null });
  }
</script>

{#snippet tool(id, icon, pressed, onclick, value = undefined)}
  <button
    type="button"
    aria-pressed={pressed}
    aria-label={t(`views-3d-${id}`)}
    title={idle ? t("views-browser-unavailable") : t(`views-3d-${id}-hint`)}
    disabled={off}
    data-view3d-tool={id}
    {onclick}
  >
    <Icon id={icon} size={16} />
    <span class="name">{t(`views-3d-${id}`)}</span>
    {#if value}<span class="value">{value}</span>{/if}
  </button>
{/snippet}

<div class="tools3d" role="group" aria-label={t("views-3d-tools")} data-view3d-tools>
  <div class="row" bind:this={row}>
    {#if open && !off}
      <button type="button" class="back" data-view3d-back title={t("views-3d-back")} aria-label={`${t(`views-3d-${open}`)}, ${t("views-3d-back")}`} onclick={() => show(null)}>
        <span class="chev" aria-hidden="true"><Icon id="chev" size={14} /></span>
        <span class="name">{t(`views-3d-${open}`)}</span>
      </button>
    {/if}
    {#if open === "levels" && !off}
      {#each levels as level (level.level_id)}
        <button type="button" class="level" aria-pressed={isShown(level.level_id)} data-view3d-level={level.level_id} onclick={() => toggleLevel(level.level_id)}>
          {level.name}
        </button>
      {/each}
    {:else if open === "cut" && !off}
      <input
        type="range"
        min={range[0]}
        max={range[1]}
        step="50"
        value={moving ?? cut ?? range[1]}
        aria-label={t("views-3d-cut-height")}
        aria-valuetext={height(moving ?? cut ?? range[1])}
        data-view3d-cut
        oninput={slide}
        onchange={() => (moving = null)}
      />
      <span class="height" aria-hidden="true">{height(moving ?? cut ?? range[1])}</span>
      <button type="button" data-view3d-uncut onclick={toggleCut}>{t("views-3d-cut-off")}</button>
    {:else}
      {@render tool("all", "cube", whole, everything)}
      {@render tool("roof", "roof", view?.show_roof ?? true, () => set({ show_roof: !view.show_roof }))}
      {@render tool("levels", "levels", !!shown, () => show("levels"), shown ? `${shown.length}/${levels.length}` : undefined)}
      {@render tool("cut", "section", cut !== null, () => (cut === null ? toggleCut() : show("cut")))}
      {@render tool("walk", "eye", walking, toggleWalk)}
      {@render tool("materials", "brush", undefined, materials)}
      {@render tool("image", "camera", undefined, image)}
    {/if}
  </div>
</div>

<style>
  .tools3d { container-type: inline-size; min-width: 0; }
  .row { display: flex; align-items: center; gap: var(--space-xs); width: fit-content; max-width: 100%; box-sizing: border-box; margin: var(--space-s) var(--space-m); padding: var(--space-xs); overflow-x: auto; border: 1px solid var(--line); border-radius: var(--radius-card); background: var(--surface-panel); }
  button { display: inline-flex; align-items: center; gap: 6px; flex: none; min-height: 28px; padding: 0 var(--space-m); border: 0; border-radius: var(--radius-badge); background: transparent; color: var(--ink); font-weight: 500; white-space: nowrap; cursor: pointer; }
  button:hover { background: var(--surface-hover); }
  button[aria-pressed="true"] { background: var(--surface-pressed); font-weight: 600; }
  button[aria-pressed="false"] { color: var(--muted); }
  button:focus-visible { outline-offset: -2px; }
  .value { color: var(--muted); font-weight: 500; }
  .back { font-weight: 600; }
  .chev { display: inline-flex; transform: rotate(180deg); }
  input[type="range"] { flex: 1 1 180px; min-width: 90px; }
  .height { flex: none; min-width: 9em; color: var(--muted); }
  /* Place réduite (vue partagée, petite fenêtre) : les icônes seules, nommées au survol et pour
     un lecteur d'écran. */
  @container (max-width: 600px) {
    button:not(.level, .back) { padding: 0 var(--space-m); }
    [data-view3d-tool] .name { display: none; }
  }
</style>
