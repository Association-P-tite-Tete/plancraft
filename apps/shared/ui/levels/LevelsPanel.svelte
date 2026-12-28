<script>
  // Panneau Niveaux et calques (S24.6) : deux onglets. Niveaux : liste du plus haut au plus bas,
  // niveau actif, ajout au-dessus ou en dessous, édition en place (double-clic, Entrée valide,
  // Échap annule), suppression confirmée, niveau fantôme ; en tête, le plan de toiture si le projet
  // a un toit (S24.23). Calques : couleur, nombre d'objets,
  // visibilité dans la vue plan, verrou, sélection rangée sur un calque. Chaque action est une
  // commande du registre (`call`, soit `ui_call`), donc annulable (INV-1, INV-3) ; aucune
  // logique propre au panneau en dehors de `levels.js`.
  import Icon from "../Icon.svelte";
  import { sortDesc, propose, parseLength, parseElevation, meters, neighbours, ghostChoice, visibleIn } from "./levels.js";

  let { call, setLevel = () => {}, t, lang = "fr", active = null, roof = null, stamp = null } = $props();

  const VIEW = "plan";
  const KINDS = ["cellar", "basement", "ground_floor", "storey", "attic"];
  const LENGTHS = ["elevation", "storey_height", "floor_thickness"];

  let tab = $state("levels");
  let levels = $state([]);
  let layers = $state([]);
  let view = $state(null);
  let error = $state(null);
  let propagate = $state(true);
  let editing = $state(null); // { id, field, text }
  let adding = $state(null); // { where, name, elevation, from }
  let confirmDel = $state(null); // { level, message }

  let shown = $derived(sortDesc(levels));
  let ghost = $derived(ghostChoice(view, levels, active));
  let near = $derived(neighbours(levels, active));

  async function reload() {
    try {
      levels = (await call("level.list", {}))?.levels ?? [];
      layers = (await call("layer.list", {}))?.layers ?? [];
      view = await call("view.get", { view_id: VIEW });
    } catch (e) {
      error = e?.message ?? String(e);
    }
  }

  // REQ-13 : relu après chaque changement signalé par la coquille (nouvel état de l'application).
  $effect(() => {
    void stamp;
    reload();
  });

  /** Écrit par une commande, puis relit ; l'erreur traduite de la commande s'affiche. */
  async function write(command, args) {
    error = null;
    try {
      await call(command, args);
      return true;
    } catch (e) {
      error = e?.message ?? String(e);
      return false;
    } finally {
      await reload();
    }
  }

  function edit(l, field) {
    const v = l[field];
    editing = { id: l.level_id, field, text: LENGTHS.includes(field) ? meters(v, lang) : v };
  }

  async function commit() {
    const e = editing;
    if (!e) return;
    const args = { level_id: e.id };
    if (e.field === "name") {
      if (!String(e.text).trim()) return;
      args.name = String(e.text).trim();
    } else {
      const v = e.field === "elevation" ? parseElevation(e.text) : parseLength(e.text);
      // REQ-12 : saisie refusée sans appel.
      if (v === null) {
        editing = { ...e, invalid: true };
        return;
      }
      args[e.field] = v;
      // REQ-05 : décaler les niveaux supérieurs selon la case.
      args.propagate = propagate;
    }
    editing = null;
    await write("level.update", args);
  }

  function key(ev) {
    if (ev.key === "Enter") commit();
    else if (ev.key === "Escape") editing = null;
  }

  function startAdd(where) {
    const from = shown.find((l) => l.level_id === active) ?? shown[0];
    if (!from) return;
    const p = propose(from, where);
    adding = { where, from, ...p, name: t("levels-new-name"), text: meters(p.elevation, lang) };
  }

  async function add() {
    const a = adding;
    const elevation = parseElevation(a.text);
    if (elevation === null || !String(a.name).trim()) {
      adding = { ...a, invalid: true };
      return;
    }
    adding = null;
    await write("level.create", {
      name: String(a.name).trim(),
      kind: a.kind,
      elevation,
      storey_height: a.storey_height,
      floor_thickness: a.floor_thickness,
    });
  }

  // REQ-06, REQ-07 : sans `force` d'abord ; un niveau occupé demande confirmation avec le nombre
  // d'objets que donne l'erreur de la commande ; `force` n'est envoyé qu'après accord.
  async function remove(l) {
    error = null;
    try {
      await call("level.delete", { level_id: l.level_id });
    } catch (e) {
      if (e?.code === "level_not_empty") confirmDel = { level: l, message: e.message };
      else error = e?.message ?? String(e);
    }
    await reload();
  }

  async function confirmRemove() {
    const c = confirmDel;
    confirmDel = null;
    await write("level.delete", { level_id: c.level.level_id, force: true });
  }

  // REQ-08 : fantôme du niveau voisin du niveau actif dans la vue plan.
  async function setGhost(choice) {
    const target = choice === "below" ? near.below : choice === "above" ? near.above : null;
    if (choice !== "none" && !target) return;
    await write("view.set_ghost_level", { view_id: VIEW, ghost_level_id: target?.level_id ?? null });
  }

  // REQ-10 : visibilité dans la vue plan et verrou, un appel par case.
  const toggleVisible = (l, on) => write("layer.update", { layer_id: l.layer_id, visibility: { [VIEW]: on } });
  const toggleLock = (l, on) => write("layer.update", { layer_id: l.layer_id, locked: on });

  // REQ-11 : la sélection entière rangée sur le calque, en un seul appel.
  async function assign(l) {
    error = null;
    let ids = [];
    try {
      ids = (await call("selection.get", {}))?.object_ids ?? [];
    } catch (e) {
      error = e?.message ?? String(e);
      return;
    }
    if (!ids.length) {
      error = t("layers-no-selection");
      return;
    }
    await write("object.set_layer", { layer_id: l.layer_id, object_ids: ids });
  }
</script>

{#snippet field(l, f)}
  <div data-field={f}>
    {#if editing?.id === l.level_id && editing.field === f}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        data-edit={f}
        class:invalid={editing.invalid}
        aria-invalid={editing.invalid ? "true" : undefined}
        bind:value={editing.text}
        onkeydown={key}
        onblur={() => (editing = null)}
        autofocus
      />
    {:else if f === "kind"}
      <select
        value={l.kind}
        aria-label={t("levels-kind")}
        onchange={(e) => write("level.update", { level_id: l.level_id, kind: e.currentTarget.value })}
      >
        {#each KINDS as k (k)}
          <option value={k}>{t(`levels-kind-${k.replace("_", "-")}`)}</option>
        {/each}
      </select>
    {:else if f === "name"}
      <button type="button" class="cell" data-pick={l.level_id} onclick={() => setLevel(l.level_id)} ondblclick={() => edit(l, f)}>
        {l.name}
      </button>
    {:else if f === "clear_height"}
      <span>{meters(l[f], lang)}</span>
    {:else}
      <button type="button" class="cell" ondblclick={() => edit(l, f)}>{meters(l[f], lang)}</button>
    {/if}
  </div>
{/snippet}

<section class="levels-panel" data-levels-panel aria-label={t("panel-levels-name")}>
  <div class="tabs" role="tablist">
    <button type="button" role="tab" data-levels-tab="levels" aria-selected={tab === "levels"} onclick={() => (tab = "levels")}>
      {t("levels-tab")}
    </button>
    <button type="button" role="tab" data-levels-tab="layers" aria-selected={tab === "layers"} onclick={() => (tab = "layers")}>
      {t("layers-tab")}
    </button>
  </div>

  {#if tab === "levels"}
    <table class="levels">
      <thead>
        <tr>
          <th>{t("levels-name")}<br />{t("levels-kind")}</th>
          <th>{t("levels-elevation")}</th>
          <th>{t("levels-storey-height")}</th>
          <th>{t("levels-clear-height")}</th>
          <th>{t("levels-floor-thickness")}</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#if roof?.available}
          <tr class:active={roof.shown}>
            <td colspan="6">
              <button type="button" class="cell roof" data-pick="roof" title={t("levels-roof-title")} aria-pressed={roof.shown} onclick={() => setLevel("roof")}>
                <Icon id="metier-roof" size={20} /> {t("levels-roof")}
              </button>
            </td>
          </tr>
        {/if}
        {#each shown as l (l.level_id)}
          <tr data-level={l.level_id} data-level-name={l.name} class:active={!roof?.shown && l.level_id === active}>
            <!-- Nom et sorte partagent une colonne : le tableau tient dans le panneau étroit. -->
            <td class="who">
              {@render field(l, "name")}
              {@render field(l, "kind")}
            </td>
            {#each ["elevation", "storey_height", "clear_height", "floor_thickness"] as f (f)}
              <td>{@render field(l, f)}</td>
            {/each}
            <td>
              <button type="button" data-level-delete={l.level_id} title={t("levels-delete")} onclick={() => remove(l)}>×</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>

    <label class="row"><input type="checkbox" data-propagate bind:checked={propagate} /> {t("levels-propagate")}</label>

    <div class="row">
      <button type="button" data-level-add="above" onclick={() => startAdd("above")}>{t("levels-add-above")}</button>
      <button type="button" data-level-add="below" onclick={() => startAdd("below")}>{t("levels-add-below")}</button>
    </div>

    {#if adding}
      <form class="add" data-level-new onsubmit={(e) => (e.preventDefault(), add())}>
        <label>{t("levels-name")} <input data-new-name bind:value={adding.name} /></label>
        <label>{t("levels-elevation")} <input data-new-elevation class:invalid={adding.invalid} bind:value={adding.text} /></label>
        <button type="submit" data-new-ok>{t("levels-add-ok")}</button>
        <button type="button" onclick={() => (adding = null)}>{t("levels-cancel")}</button>
      </form>
    {/if}

    {#if confirmDel}
      <div class="confirm" role="alertdialog" data-level-confirm>
        <p>{confirmDel.message}</p>
        <button type="button" data-confirm-ok onclick={confirmRemove}>{t("levels-delete")}</button>
        <button type="button" data-confirm-cancel onclick={() => (confirmDel = null)}>{t("levels-cancel")}</button>
      </div>
    {/if}

    <fieldset class="ghost" data-ghost={ghost}>
      <legend>{t("levels-ghost")}</legend>
      {#each ["none", "below", "above"] as g (g)}
        <label>
          <input
            type="radio"
            name="ghost"
            value={g}
            data-ghost-choice={g}
            checked={ghost === g}
            disabled={(g === "below" && !near.below) || (g === "above" && !near.above)}
            onchange={() => setGhost(g)}
          />
          {t(`levels-ghost-${g}`)}
        </label>
      {/each}
    </fieldset>
  {:else}
    <ul class="layers">
      {#each layers as l (l.layer_id)}
        <li
          data-layer={l.layer_id}
          data-layer-name={l.name}
          ondragover={(e) => e.preventDefault()}
          ondrop={(e) => (e.preventDefault(), assign(l))}
        >
          <span class="swatch" style:background={l.color ?? "transparent"}></span>
          <span class="name">{l.name}</span>
          <span class="count" data-count>{l.object_count}</span>
          <label title={t("layers-visible")}>
            <input type="checkbox" data-layer-visible checked={visibleIn(l, VIEW)} onchange={(e) => toggleVisible(l, e.currentTarget.checked)} />
            <span class="sr">{t("layers-visible")}</span>
          </label>
          <label title={t("layers-locked")}>
            <input type="checkbox" data-layer-locked checked={l.locked} onchange={(e) => toggleLock(l, e.currentTarget.checked)} />
            <span class="sr">{t("layers-locked")}</span>
          </label>
          <button type="button" data-layer-assign={l.layer_id} title={t("layers-assign")} onclick={() => assign(l)}>⤵</button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</section>

<style>
  .roof { display: inline-flex; align-items: center; gap: 6px; }
  .levels-panel { display: grid; grid-template-columns: minmax(0, 1fr); gap: 6px; padding: 6px; font-size: 0.923rem; }
  .tabs { display: flex; gap: 4px; }
  .tabs button[aria-selected="true"] { border-bottom: 2px solid var(--accent); }
  table { border-collapse: collapse; width: 100%; }
  /* Les en-têtes passent à la ligne : aucune colonne ne sort du panneau. */
  th, td { padding: 2px 3px; text-align: left; vertical-align: top; }
  th { font-size: 0.846rem; line-height: 1.2; }
  .who { width: 100%; overflow-wrap: anywhere; }
  [data-field] { min-height: 24px; display: flex; align-items: center; }
  [data-field] select, [data-field] input { width: 100%; min-width: 0; }
  /* WebKit compte le texte entier d'un choix resserré dans la largeur de sa cellule. */
  [data-field] select { contain: paint; }
  [data-field="kind"] { margin-top: 2px; }
  .ghost { min-width: 0; margin: 0; }
  tr.active { background: var(--accent-soft, rgba(0, 0, 0, 0.06)); }
  .cell { border: none; background: none; padding: 0; text-align: left; cursor: default; }
  input.invalid { outline: 2px solid var(--warn); }
  .row, .add { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .layers { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  .layers li { display: grid; grid-template-columns: 12px 1fr auto auto auto auto; gap: 6px; align-items: center; }
  .swatch { width: 12px; height: 12px; border: 1px solid var(--line); }
  .count { color: var(--muted); }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  .error { color: var(--warn); }
</style>
