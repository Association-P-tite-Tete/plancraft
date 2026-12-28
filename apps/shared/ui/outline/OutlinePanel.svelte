<script>
  // Panneau Objets (S24.22) : l'arbre de `project.tree`, par catégorie ou par pièce, avec une
  // recherche. Il rend le plan lisible sans la vue (S14.14/REQ-08) : flèches pour parcourir et
  // déplier, Entrée pour choisir l'objet dans la vue (`selection.set`), Maj+Entrée pour
  // l'ajouter à la sélection. L'œil masque dans le plan (`view.visibility.set`).
  import { tick, untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { api } from "../../../desktop/ui/src/lib/api.js";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import { ICONS, isObject, objectIds, pathTo, press, rows } from "./outline.js";

  let { state: app, t, run } = $props();

  /** Vue plan que règle l'œil. */
  const PLAN = "plan";
  /** Attente après la dernière lettre tapée, en ms. */
  const TYPING_MS = 150;
  /** Hauteur d'une ligne au texte normal ; au doigt ou au stylet, elle se touche (S14.15/REQ-07). */
  const ROW_PX = 28;
  const TOUCH_ROW_PX = 44;
  const BASE_PX = 13;
  /** Lignes dessinées hors de la fenêtre. */
  const OVERSCAN = 8;

  let group = $state("category");
  let query = $state("");
  let asked = $state("");
  let nodes = $state.raw([]);
  let ready = $state(false);
  let selected = $state.raw([]);
  let at = $state(0);
  let tree = $state();
  const open = new SvelteSet();

  /** Ligne choisie dans l'arbre : une lucarne se surligne avec son toit. */
  let picked = $state(null);
  /** Objet choisi que l'arbre n'a pas encore montré. */
  let pending = null;
  /** Document que montre l'arbre. */
  let current = null;

  /** Filtres de la vue à la dernière lecture de la sélection. */
  let filters = null;

  let doc = $derived(app?.status?.doc);
  let project = $derived(app?.status?.project);
  let level = $derived(app?.levels?.active ?? app?.status?.level_id ?? null);
  let list = $derived(rows(nodes, open, asked !== ""));
  let active = $derived(list[Math.min(at, list.length - 1)]);

  // Seules les lignes visibles sont dessinées : un projet peut compter des milliers d'objets.
  const textScale = () => Math.max(1, parseFloat(getComputedStyle(document.documentElement).fontSize) / BASE_PX || 1);
  let scale = $state(textScale());
  // Une souris branchée ou retirée change le pointeur principal.
  const coarse = globalThis.matchMedia?.("(pointer: coarse)");
  let touched = $state(Boolean(coarse?.matches));
  $effect(() => {
    const change = () => (touched = coarse.matches);
    coarse?.addEventListener?.("change", change);
    return () => coarse?.removeEventListener?.("change", change);
  });
  let rowPx = $derived(Math.round((touched ? TOUCH_ROW_PX : ROW_PX) * scale));
  let scrollTop = $state(0);
  let height = $state(0);
  let first = $derived(Math.max(0, Math.floor(scrollTop / rowPx) - OVERSCAN));
  let shown = $derived(list.slice(first, Math.ceil((scrollTop + (height || 800)) / rowPx) + OVERSCAN));

  /** Ce que la vue masque ou montre à part. */
  let masks = $derived(
    JSON.stringify([app?.views?.trades?.map((x) => x.visible), app?.views?.hidden, app?.views?.shown]),
  );
  // Ce qui change l'arbre : document, niveau, historique, filtres de la vue, langue, rangement.
  let stamp = $derived(
    JSON.stringify([
      doc,
      project,
      group === "category" ? level : null,
      app?.status?.history_len,
      app?.status?.history_applied,
      masks,
      app?.lang,
      group,
      asked,
    ]),
  );

  /** Autre document, même de même nom : rien ne reste du précédent. */
  function reset() {
    open.clear();
    [query, asked, nodes, ready, selected, picked, at, scrollTop] = ["", "", [], false, [], null, 0, 0];
    [pending, filters] = [null, null];
    if (tree) tree.scrollTop = 0;
  }

  let turn = 0;
  async function load() {
    const mine = ++turn;
    if (doc !== current) {
      current = doc;
      reset();
    }
    if (!project || (group === "category" && !level)) {
      [nodes, ready] = [[], false];
      return;
    }
    const input = { group_by: group, view_id: PLAN };
    if (group === "category") input.level_ids = [level];
    if (asked) input.query = asked;
    if (app.lang) input.lang = app.lang;
    try {
      const out = await api.call("project.tree", input);
      // Une réponse plus récente a déjà été demandée.
      if (mine !== turn) return;
      const id = active?.node.id;
      [nodes, ready] = [out.nodes ?? [], true];
      // La ligne courante reste la même, quel que soit son nouveau rang.
      const same = rows(nodes, open, asked !== "").findIndex((r) => r.node.id === id);
      if (same >= 0) at = same;
      reveal();
    } catch {
      if (mine === turn) [nodes, ready] = [[], false];
    }
  }

  $effect(() => {
    stamp;
    untrack(load);
  });
  $effect(() => {
    const text = query.trim();
    const wait = setTimeout(() => (asked = text), TYPING_MS);
    return () => clearTimeout(wait);
  });
  // La sélection change aussi dans la vue : relue quand son empreinte ou les filtres changent, et
  // non à chaque mouvement de la souris ; sa branche se déplie.
  let selection = $derived(`${doc}|${app?.selection_key}|${masks}`);
  $effect(() => {
    selection;
    untrack(readSelection);
  });

  async function readSelection() {
    const from = doc;
    let now = [];
    try {
      if (project) now = (await api.call("selection.get", {})).object_ids ?? [];
    } catch {
      // Sans document : rien de choisi.
    }
    if (from !== doc) return;
    // Masquer retire un objet de la sélection et le remontrer l'y remet : l'arbre ne bouge pas,
    // ni quand un objet en est retiré.
    const masked = filters !== null && masks !== filters;
    filters = masks;
    if (JSON.stringify(now) === JSON.stringify(selected)) return;
    const last = now.at(-1);
    pending = masked || selected.includes(last) ? null : last;
    selected = now;
    reveal();
  }

  /** Déplie, une fois, la branche de l'objet qui vient d'être choisi et amène sa ligne à
   *  l'écran (REQ-07). Une relecture de l'arbre ne le refait pas. */
  function reveal() {
    const id = pending;
    const path = id && pathTo(nodes, id);
    if (!path) return;
    pending = null;
    // Choisi depuis l'arbre, sur sa ligne ou celle d'une de ses parties.
    if (active?.node.object_id === id) {
      go(list.indexOf(active));
      return;
    }
    path.forEach((x) => open.add(x));
    go(rows(nodes, open, asked !== "").findIndex((r) => r.node.id === id));
  }

  async function go(to) {
    if (to < 0) return;
    at = to;
    await tick();
    if (!tree) return;
    const top = to * rowPx;
    if (top < tree.scrollTop) tree.scrollTop = top;
    else if (top + rowPx > tree.scrollTop + tree.clientHeight) tree.scrollTop = top + rowPx - tree.clientHeight;
    scrollTop = tree.scrollTop;
  }

  function toggle(id, on = !open.has(id)) {
    if (on) open.add(id);
    else open.delete(id);
  }

  /** Choisit l'objet dans le plan : masqué, il est remontré ; ailleurs, son niveau s'affiche. */
  async function choose(node, add = false) {
    const id = node.object_id;
    if (!id) return;
    picked = node.id;
    await run(
      (async () => {
        const adding = !add || !selected.includes(id);
        if (adding && node.visible === false) await api.call("view.visibility.set", { view_id: PLAN, show: [id] });
        const out = await api.call("selection.set", { object_ids: [id], mode: add ? "toggle" : "replace" });
        const item = out?.selection?.find((x) => x.id === id);
        // Le plan de toiture montre les toits de tous les niveaux, et eux seuls.
        const seen = app.levels?.roof?.shown ? ["roof", "dormer", "roof_window"].includes(item?.category) : item?.level_id === level;
        if (item?.level_id && !seen) await api.setLevel(item.level_id);
      })(),
    );
    await readSelection();
  }

  function groupBy(g) {
    [group, at] = [g, 0];
    pending = selected.at(-1) ?? null;
  }

  /** L'œil : masque ou montre l'objet, ou tous ceux de la branche (REQ-09). */
  function eye(node) {
    const ids = objectIds(node);
    if (ids.length) run(api.call("view.visibility.set", { view_id: PLAN, [node.visible ? "hide" : "show"]: ids }));
  }

  function click(e, i) {
    at = i;
    const { node, expanded } = list[i];
    if (node.object_id) choose(node, e.shiftKey);
    else if (expanded !== undefined && !asked) toggle(node.id);
  }

  function keydown(e) {
    if (e.ctrlKey || e.metaKey || e.altKey || !active) return;
    const { node, expanded } = active;
    const i = list.indexOf(active);
    let done = true;
    if (e.key === "Enter" || e.key === " ") {
      if (node.object_id) choose(node, e.shiftKey);
      else if (expanded !== undefined) toggle(node.id);
    } else if (e.key.toLowerCase() === "m") {
      eye(node);
    } else {
      const to = press(e.key, list, i, asked !== "");
      if (!to) done = false;
      else if (to.open) toggle(to.open, true);
      else if (to.close) toggle(to.close, false);
      else go(to.at);
    }
    if (!done) return;
    e.preventDefault();
    e.stopPropagation();
  }

  const isSelected = (node) => selected.includes(node.object_id) && (isObject(node) || node.id === picked);
  const rowId = (node) => `outline-${node.id.replaceAll("/", "-")}`;
  const color = (id) => `var(--trade-${{ roof: "structure", furniture: "kitchen-bath" }[id] ?? id.replaceAll("_", "-")})`;
</script>

<svelte:window onresize={() => (scale = textScale())} />

<section class="outline-panel" aria-label={t("panel-outline-name")} data-outline-panel>
  {#if project}
    <input
      type="search"
      placeholder={t("outline-search")}
      aria-label={t("outline-search")}
      data-outline-search
      bind:value={query}
    />
    <div class="groups">
      <Segmented
        fill
        label={t("outline-group")}
        value={group}
        items={["category", "room"].map((g) => ({ id: g, label: t(`outline-group-${g}`), attrs: { "data-outline-group": g } }))}
        pick={groupBy}
      />
    </div>
  {/if}
  {#if list.length}
    <p class="hint" id="outline-hint">{t("outline-hint")}</p>
    <div
      class="tree"
      role="tree"
      tabindex="0"
      aria-label={t("outline-tree")}
      aria-describedby="outline-hint"
      aria-multiselectable="true"
      aria-activedescendant={active && rowId(active.node)}
      data-outline-tree
      bind:this={tree}
      bind:clientHeight={height}
      onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
      onkeydown={keydown}
    >
      <div class="space" role="presentation" style:height="{list.length * rowPx}px">
        {#each shown as row, k (row.node.id)}
          {@const { node, expanded } = row}
          {@const i = first + k}
          <!-- Le clavier est traité par l'arbre. -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id={rowId(node)}
            class="row"
            class:branch={!node.object_id}
            class:current={row === active}
            class:off={node.visible === false}
            role="treeitem"
            tabindex="-1"
            aria-level={row.level}
            aria-setsize={row.size}
            aria-posinset={row.pos}
            aria-expanded={expanded}
            aria-selected={isSelected(node)}
            data-outline-row={node.id}
            data-object={node.object_id}
            style:top="{i * rowPx}px"
            style:height="{rowPx}px"
            style:padding-left="{(row.level - 1) * 14 + 4}px"
            onclick={(e) => click(e, i)}
          >
            {#if expanded === undefined}
              <span class="twist" aria-hidden="true"></span>
            {:else}
              <!-- Déplier un objet qui en porte d'autres (une pièce, un toit) sans le choisir. -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span class="twist" aria-hidden="true" data-outline-twist onclick={(e) => { e.stopPropagation(); at = i; toggle(node.id); }}>{expanded ? "▾" : "▸"}</span>
            {/if}
            {#if row.level === 1 && ICONS[node.id]}
              <span class="badge" style:--trade={color(node.id)}><Icon id={ICONS[node.id]} size={20} /></span>
            {/if}
            <span class="name" title={node.label}>{node.label}</span>
            {#if expanded !== undefined}
              <span class="count">{node.count}</span>
            {:else if node.detail}
              <span class="detail">{node.detail}</span>
            {/if}
            {#if objectIds(node).length}
              <button
                type="button"
                class="eye"
                tabindex="-1"
                aria-pressed={node.visible !== false}
                aria-label={t(node.visible === false ? "outline-show" : "outline-hide", { name: node.label })}
                title={t(node.visible === false ? "outline-show" : "outline-hide", { name: node.label })}
                data-outline-eye={node.id}
                onclick={(e) => { e.stopPropagation(); eye(node); }}
              >
                <Icon id="eye" size={16} />
              </button>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  {:else if !project || ready}
    <p class="hint" data-outline-empty>
      {t(!project ? "outline-no-project" : asked ? "outline-no-match" : "outline-empty")}
    </p>
  {/if}
</section>

<style>
  .outline-panel { display: flex; flex-direction: column; gap: var(--space-m); height: 100%; min-height: 0; padding: var(--space-l) var(--space-m); box-sizing: border-box; }
  input, .groups, .hint { flex: none; }
  input { margin: 0 4px; min-height: 34px; padding: var(--space-xs) var(--space-l); border: 1px solid var(--line); border-radius: var(--radius-large); background: var(--surface-field); color: var(--ink); }
  .groups { margin: 0 4px; }
  .hint { margin: 0 6px; color: var(--muted); font-size: 0.923rem; }
  .tree { flex: 1 1 auto; min-height: 120px; overflow: auto; }
  .space { position: relative; min-width: 100%; }
  .row { position: absolute; left: 0; right: 0; box-sizing: border-box; display: flex; align-items: center; gap: 6px; padding-right: 4px; border: 1px dashed transparent; border-radius: var(--radius-badge); cursor: pointer; white-space: nowrap; }
  .row:hover { background: var(--surface-hover); }
  .row.branch { font-weight: 600; }
  .row.off > :not(.eye) { color: var(--muted); }
  .row.off .badge { filter: grayscale(1); }
  .tree:focus-visible .row.current { border-color: var(--ink); }
  .row[aria-selected="true"] { background: color-mix(in srgb, var(--selection) 10%, var(--surface-panel)); border-style: solid; border-color: var(--selection); }
  .row[aria-selected="true"] > :is(.count, .detail) { color: var(--ink); }
  .twist { flex: none; width: 16px; text-align: center; }
  .badge { display: inline-flex; flex: none; color: var(--trade); }
  .name { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .count, .detail { flex: none; color: var(--muted); font-weight: 400; font-variant-numeric: tabular-nums; }
  .eye { flex: none; display: inline-flex; align-items: center; justify-content: center; min-width: 24px; min-height: 24px; padding: 0; border: 0; background: transparent; color: var(--ink); cursor: pointer; position: relative; }
  /* Fermé : l'œil est barré, pas seulement plus clair. */
  .eye[aria-pressed="false"]::after { content: ""; position: absolute; left: 4px; right: 4px; top: 50%; border-top: 2px solid currentColor; transform: rotate(-45deg); }
</style>
