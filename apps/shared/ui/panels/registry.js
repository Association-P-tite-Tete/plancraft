// Composants des panneaux déclarés dans data/ui/panels.json (S24.2) : clé `component` du
// manifeste → import paresseux du composant Svelte. Un panneau se branche ici et dans le
// manifeste, sans toucher aux coquilles du bureau ni du navigateur. Le contrôle
// scripts/checks/panels_check.py vérifie que chaque panneau déclaré a son entrée.
export const PANELS = {
  inspector: () => import("../../../desktop/ui/src/panels/InspectorPanel.svelte"),
  library: () => import("../../../desktop/ui/src/panels/LibraryPanel.svelte"),
  journal: () => import("../../../desktop/ui/src/panels/JournalPanel.svelte"),
  phases: () => import("../../../desktop/ui/src/panels/PhasesPanel.svelte"),
  levels: () => import("../../../desktop/ui/src/panels/LevelsPanel.svelte"),
  sheets: () => import("./sheets/SheetsPanel.svelte"),
  diagnostics: () => import("./diagnostics/DiagnosticsPanel.svelte"),
  defects: () => import("./defects/DefectsPanel.svelte"),
  issues: () => import("./issues/IssuesPanel.svelte"),
  dossier: () => import("./dossier/DossierPanel.svelte"),
  rooms: () => import("../../../desktop/ui/src/panels/RoomsPanel.svelte"),
  outline: () => import("../outline/OutlinePanel.svelte"),
  help: () => import("../help/HelpPanel.svelte"),
  elec: () => import("./elec/ElecPanel.svelte"),
  energy: () => import("./energy/Energy.svelte"),
  takeoff: () => import("../../../desktop/ui/src/panels/TakeoffPanel.svelte"),
  checks: () => import("../../../desktop/ui/src/panels/ChecksPanel.svelte"),
  materials: () => import("../../../desktop/ui/src/panels/MaterialsPanel.svelte"),
  assistant: () => import("./assistant/AssistantPanel.svelte"),
  site: () => import("../../../desktop/ui/src/panels/SitePanel.svelte"),
};

/** Chargeur du composant `component`, ou `null` s'il n'est pas enregistré. */
export function loader(component) {
  return Object.hasOwn(PANELS, component) ? PANELS[component] : null;
}
