// État d'application de test : un mur sélectionné, inspecteur de `wall.update`.
import panelsData from "../../../../data/ui/panels.json";
import palettes from "./palette.generated.json";
export const strings = {
  "app-export": "Exporter",
  "panel-sheets-name": "Feuilles",
  "panel-diagnostics-name": "Diagnostics",
  "panel-diagnostics-alerts": "{ $count } diagnostic(s) expiré(s) ou bientôt expiré(s).",
  "panel-diagnostics-until": "valable jusqu'au { $date } (exclu)",
  "diagnostic-type-electrical": "Électricité",
  "diagnostic-type-dpe": "DPE",
  "diagnostic-status-valid": "Valide",
  "diagnostic-status-expiring-soon": "Expire bientôt",
  "diagnostic-status-expired": "Expiré",
  "panel-dossier-name": "Dossier acquéreur",
  "panel-dossier-done": "{ $pages } pages écrites dans { $path }.",
  "dossier-section-diagnostics": "Diagnostics",
  "panel-dossier-warning-rule-unverified": "Surface calculée avec une règle non vérifiée",
  "panel-sheets-new": "Nouvelle feuille",
  "panel-sheets-new-name": "Feuille",
  "panel-sheets-viewports": "{ $count } vue(s)",
  "sheet-editor-scale": "Échelle",
  "sheet-editor-clipped": "La vue dépasse son cadre",
  "sheet-editor-names-hidden": "Noms non dessinés : { $names }",
  "sheet-editor-revision-add": "Ajouter",
  "views-tab-plan": "Plan",
  "views-tab-3d": "3D",
  "views-split": "Partager la vue",
  "views-close": "Fermer l'onglet",
  "views-tabs": "Vues ouvertes",
  "views-trades": "Métiers affichés sur le plan",
  "views-trades-all": "Tout",
  "views-trades-all-hint": "Afficher tous les métiers",
  "views-trades-hint": "Clic : afficher ou masquer.",
  "views-trade-structure": "Murs",
  "views-trade-rooms": "Pièces",
  "views-trade-electricity": "Électricité",
  "views-trade-water": "Eau",
  "views-trade-kitchen-bath": "Aménagement",
  "views-trade-dimensions": "Cotes",
  "variant-label": "Variante",
  "variant-compare": "Comparer",
  "variant-compare-title": "Comparer les variantes",
  "variant-compare-pick": "Variantes comparées (2 à 4)",
  "variant-compare-count": "Choisir de 2 à 4 variantes à comparer ({ $count } choisie(s)).",
  "variant-compare-habitable": "Surface habitable",
  "variant-compare-floor": "Surface de plancher",
  "variant-compare-rooms": "Pièces",
  "variant-compare-cost": "Coût estimé",
  "variant-compare-area": "{ $value } m²",
  "variant-compare-amount": "{ $value } € HT",
  "variant-compare-missing": "non calculé",
  "variant-compare-no-image": "Pas d'image du plan sur cette machine.",
  "variant-compare-show": "Afficher cette variante",
  "variant-compare-active": "Variante affichée",
  "app-level": "Niveau",
  "app-assistant-connected": "Assistant connecté",
  "app-toolbar": "Outils",
  "app-open-hint": "Ouvrez un projet",
  "tool-select": "Sélection",
  "tool-wall": "Mur",
  "tool-wall-hint": "Cliquez les points du mur",
  "menu-edit-undo": "Annuler",
  "menu-edit-redo": "Rétablir",
  "menu-view-fit": "Tout voir",
  "inspector-title": "Propriétés",
  "replace_all-source": "Modèle : { $name } ({ $count } dans le projet)",
  "replace_all-target": "Remplacer par",
  "replace_all-scope": "Portée",
  "replace_all-scope-project": "Tout le projet",
  "replace_all-scope-level": "Niveau affiché",
  "replace_all-scope-selection": "Sélection",
  "replace_all-apply": "Remplacer",
  "replace_all-result": "{ $replaced } remplacé(s), { $skipped } laissé(s) : le modèle ne tient pas.",
  "replace_all-no-target": "Aucun autre modèle de cette catégorie.",
  "inspector-empty": "Aucun objet sélectionné.",
  "inspector-readonly": "Pas de propriété modifiable.",
  "inspector-category-wall": "Mur",
  "inspector-field-thickness": "Épaisseur (mm)",
  "inspector-field-height": "Hauteur (mm)",
  "inspector-field-alignment": "Alignement",
  "inspector-value-center": "Axe",
  "inspector-value-left": "Face gauche",
  "inspector-value-right": "Face droite",
  "log-title": "Journal des commandes",
  "legend-phase-title": "Phases",
  "legend-phase-kept": "Existant conservé",
  "legend-phase-demolished": "À démolir",
  "legend-phase-new": "Neuf",
  "legend-phase-overlay": "Superposé",
  "legend-phase-show": "Phases",
  "legend-phase-tool": "Objet créé : { $state }",
  "legend-phase-state": "État : { $state }",
  "journal-title": "Journal",
  "journal-tab-history": "Historique",
  "journal-tab-commands": "Commandes",
  "journal-origin-user": "vous",
  "journal-origin-agent": "assistant",
  "journal-back-here": "Revenir ici",
  "journal-empty": "Aucune opération pour l'instant.",
  "log-origin-ui": "interface",
  "log-origin-mcp": "assistant",
  "log-error": "échec : { $code }",
  "status-modified": "Modifié",
  "status-saved": "Enregistré",
  "status-scale": "Échelle { $scale }",
  "status-zoom": "Zoom { $zoom } %",
  "status-cursor": "x { $x } · y { $y } mm",
  "status-commands": "{ $count } commande(s)",
  "tool-place-hint": "Cliquez pour poser l'objet",
  "panel-library-title": "Bibliothèque",
  "panel-library-search": "Rechercher un objet",
  "panel-library-category": "Catégorie",
  "panel-library-empty": "Aucun objet trouvé.",
  "panel-library-realistic": "Modèle réaliste dans les images de présentation",
  "panel-library-catalog": "Catalogue",
  "panel-library-blocks-title": "Mes blocs",
  "panel-library-blocks-name": "Nom du bloc",
  "panel-library-blocks-save": "Enregistrer la sélection",
  "panel-library-blocks-empty": "Aucun bloc enregistré.",
  "mode-label": "Mode",
  "mode-simple": "Simple",
  "mode-advanced": "Avancé",
  "inspector-advanced-hint": "Paramètres avancés modifiés : visibles en mode avancé.",
};

const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"></svg>';
const libraryItem = (item_id, name, category) => ({
  item_id, name, category, name_key: `library-item-${item_id}`, subcategory: "seating",
  layer: "furniture", mounting: "floor", size: [1000, 900, 800], license: "MIT OR Apache-2.0",
  author: "Contributeurs", source: "https://example.org", thumbnail: svg,
});

/** Catalogue factice : deux catégories, recherche par nom. */
export function fakeLibrary(query, category) {
  const categories = [
    { category: "living", name: "Séjour", subcategories: [], count: 2 },
    { category: "bathroom", name: "Salle de bains", subcategories: [], count: 1 },
  ];
  const all = [
    { ...libraryItem("sofa-3", "Canapé 3 places", "living"), realistic: { license: "CC0-1.0" } },
    libraryItem("armchair", "Fauteuil", "living"),
    libraryItem("wc", "WC", "bathroom"),
  ];
  const items = query
    ? all.filter((i) => i.name.toLowerCase().includes(query.toLowerCase()))
    : all.filter((i) => i.category === category);
  return { categories, items };
}

export const wallForm = {
  object_id: "0193d2a0-0000-7000-8000-000000000010",
  category: "wall",
  command: "wall.update",
  id_field: "wall_id",
  advanced_hint: false,
  fields: [
    { name: "alignment", kind: "choice", value: "center", description: "", minimum: null, maximum: null, exclusive_minimum: false, editable: true,
      choices: [{ value: "center", description: "" }, { value: "left", description: "" }, { value: "right", description: "" }] },
    { name: "height", kind: "number", value: 2500, description: "Hauteur en mm.", minimum: 0, maximum: null, exclusive_minimum: true, editable: true, choices: [] },
    { name: "thickness", kind: "number", value: 200, description: "Épaisseur en mm.", minimum: 0, maximum: null, exclusive_minimum: true, editable: true, choices: [] },
    { name: "start", kind: "point", value: [0, 0], description: "", minimum: null, maximum: null, exclusive_minimum: false, editable: true, choices: [] },
  ],
};

/** Palettes du registre (générées par le test `s14_9_palette_de_l_interface_a_jour`). */
export { palettes };

/** Panneaux déclarés (data/ui/panels.json) tels que `ui.panels.list` les rend dans `mode`. */
export function declaredPanels(mode = "advanced") {
  return panelsData.panels
    .filter((p) => mode === "advanced" || p.mode === "simple")
    .map((p) => ({ id: p.id, component: p.component, name: strings[`panel-${p.id}-name`] ?? p.id, icon: p.icon, slot: p.slot, refresh: p.refresh }));
}

/** Disposition par défaut : panneaux déclarés ouverts, dans leur emplacement. */
export function defaultLayout() {
  const slots = { left: [], right: [], bottom: [] };
  for (const p of panelsData.panels.filter((p) => p.open)) slots[p.slot].push(p.id);
  const active = Object.fromEntries(Object.entries(slots).filter(([, ids]) => ids.length).map(([s, ids]) => [s, ids[0]]));
  return { slots, active, sizes: {} };
}

export function appState(over = {}) {
  return {
    lang: "fr",
    strings,
    status: {
      project: "Maison", doc: "doc-1", path: null, modified: true, tool: "select", scale: "1:50", zoom: 100,
      level_id: "L1", cursor: [1234.4, -50], drawing_length: null, assistants: 0, log_len: 3, history_len: 4, history_applied: 4,
      mode: "advanced", tools: ["select", "wall", "partition", "place", "dimension", "section", "layer"],
      palette: palettes.advanced,
    },
    levels: { levels: [{ level_id: "L0", name: "Rez-de-chaussée" }, { level_id: "L1", name: "Étage" }], active: "L1" },
    inspector: wallForm,
    selection_count: 1,
    panels: declaredPanels(),
    layout: defaultLayout(),
    views: viewTabs(),
    ...over,
  };
}

/** Onglets de vues (S24.3) : plan, 3D et une coupe, partagés plan | 3D. */
export function viewTabs() {
  return {
    tabs: [
      { tab_id: "plan", kind: "plan", title: "Plan", pane: "left" },
      { tab_id: "3d", kind: "3d", id: "3d", title: "3D", pane: "right" },
      { tab_id: "S1", kind: "section", id: "S1", title: "Coupe AA", pane: "left" },
    ],
    split: true,
    ratio: 0.5,
    active: { left: "plan", right: "3d" },
    trades: ["structure", "rooms", "electricity", "water", "kitchen_bath", "dimensions"].map((id) => ({
      id,
      visible: id !== "water",
      count: 1,
    })),
  };
}

/** Vue 3D affichée (S24.24) : maison entière, lieu connu. */
export function view3dFixture(over = {}) {
  return {
    view_id: "3d",
    mode: "orbit",
    show_roof: true,
    height_range: [-2500, 6000],
    shadows: true,
    located: true,
    sun: null,
    ...over,
  };
}

/** Légende des phases : une cloison démolie et une neuve, code français. */
export function phasesFixture(over = {}) {
  return {
    shown: true,
    view_phase: null,
    states: [
      { state: "kept", color: "#000000", line: "solid", hatch: "none", ink_outline: false, count: 4, view: "existing" },
      { state: "demolished", color: "#E8C800", line: "dashed", hatch: "diagonal", ink_outline: true, count: 1, view: "demolition" },
      { state: "new", color: "#D62828", line: "solid", hatch: "solid", ink_outline: false, count: 1, view: "project" },
    ],
    ...over,
  };
}

/** Moteur factice : note les appels, rend l'état et des lignes de journal. */
export function fakeBackend(state, logTotal = 3) {
  const calls = [];
  const rowsAsked = [];
  return {
    calls,
    rowsAsked,
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "ui_state") return state;
      if (cmd === "ui_compare_variants") return fakeCompare(args.variantIds);
      if (cmd === "ui_thumbnail") return { item_id: args.itemId, png_base64: `PNG${args.size}`, source: "model" };
      if (cmd === "ui_library") return fakeLibrary(args.query, args.category);
      if (cmd === "ui_blocks") {
        return { blocks: [{ block_id: "B1", name: "Salle d'eau type", thumbnail: svg, created_at: "2026-12-17T10:00:00Z", count: 4 }] };
      }
      if (cmd === "ui_journal_rows") {
        // Historique : plus récente en tête ; l'état courant décide du nombre d'opérations.
        const n = state.status.history_len ?? 0;
        const to = Math.min(args.to, n);
        return Array.from({ length: Math.max(0, to - args.from) }, (_, i) => {
          const k = n - (args.from + i);
          return {
            op_id: `op-${k}`,
            command: k === 1 ? "partition.create" : "wall.create",
            summary: k === 1 ? "Cloison 2,57 m" : `Mur ${k}`,
            origin: k % 2 ? "user" : "agent",
            undone: k > (state.status.history_applied ?? n),
          };
        });
      }
      if (cmd === "ui_log_rows") {
        rowsAsked.push([args.from, args.to]);
        const to = Math.min(args.to, logTotal);
        return Array.from({ length: Math.max(0, to - args.from) }, (_, i) => ({
          seq: args.from + i + 1,
          command: (args.from + i) % 2 ? "wall.update" : "wall.create",
          origin: (args.from + i) % 3 ? "ui" : "mcp",
          error: null,
        }));
      }
      return null;
    },
    listen: async () => () => {},
  };
}

/** Trois variantes : la principale, puis A (courante) et B. */
export const variantsFixture = {
  variants: [
    { variant_id: "P0", name: "Principale", main: true, active: false, changes: 0 },
    { variant_id: "VA", name: "Option A", main: false, active: true, changes: 3 },
    { variant_id: "VB", name: "Option B", main: false, active: false, changes: 5 },
  ],
};

/** Indicateurs factices de `variant.compare`, dans l'ordre demandé. */
export function fakeCompare(ids) {
  const byId = {
    P0: { name: "Principale", habitable_mm2: 85_400_000, floor_mm2: 92_000_000, rooms: 5, estimate_ht_cents: 1_234_550 },
    VA: { name: "Option A", habitable_mm2: 88_000_000, floor_mm2: 95_500_000, rooms: 6, estimate_ht_cents: null },
    VB: { name: "Option B", habitable_mm2: null, floor_mm2: 90_000_000, rooms: 4, estimate_ht_cents: 980_000 },
  };
  return {
    variants: ids.map((id) => ({ variant_id: id, ...byId[id], plan_png: id === "VB" ? null : "iVBORw0KGgo=" })),
    warnings: [],
  };
}
