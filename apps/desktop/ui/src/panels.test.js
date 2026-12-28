// S14.1 : panneaux de l'application, pilotés avec un moteur factice (REQ-02, REQ-04 à REQ-07,
// REQ-10, REQ-14).
import { describe, it, expect, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, phasesFixture } from "./fixtures.js";

let backend;
beforeEach(() => {
  backend = fakeBackend(appState());
  setBackend(backend);
});

describe("barre d'outils", () => {
  it("montre les outils, le sélecteur de niveau, et lance l'outil Mur (REQ-02, REQ-04)", async () => {
    const rail = render(App, { panel: "rail" });
    await waitFor(() => expect(rail.container.querySelector("[data-tool=wall]")).toBeTruthy());
    await fireEvent.click(rail.container.querySelector("[data-tool=wall]"));
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "wall" }]);
    rail.unmount();
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-levels]")).toBeTruthy());
    const levels = [...container.querySelectorAll("[data-level-pick]")];
    expect(levels.map((b) => b.textContent.trim())).toEqual(["Rez-de-chaussée", "Étage"]);
    expect(levels.map((b) => b.getAttribute("aria-pressed"))).toEqual(["false", "true"]);
    await fireEvent.click(levels[0]);
    expect(backend.calls).toContainEqual(["ui_set_level", { levelId: "L0" }]);
    await fireEvent.click(container.querySelector("[data-action=undo]"));
    expect(backend.calls).toContainEqual(["ui_action", { name: "undo" }]);
  });

  it("S24.25/REQ-01 : projet, niveaux, phase, mode, annuler, rétablir et Exporter, dans cet ordre", async () => {
    const s = appState();
    s.status = { ...s.status, mode: "simple", phases: { ...phasesFixture(), active_phase: "new" } };
    backend = fakeBackend(s);
    setBackend(backend);
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-action=export]")).toBeTruthy());
    const parts = ["[data-project-name]", "[data-levels]", "[data-active-phase]", "[data-mode]", "[data-action=undo]", "[data-action=redo]", "[data-action=export]"];
    const found = [...container.querySelectorAll(parts.join())];
    expect(found.map((el) => parts.findIndex((p) => el.matches(p)))).toEqual([0, 1, 2, 3, 4, 5, 6]);
    expect(found[0].textContent).toBe("Maison");
    await fireEvent.click(found[6]);
    expect(backend.calls).toContainEqual(["ui_action", { name: "export" }]);
  });

  it("affiche l'indicateur « assistant connecté » (REQ-14)", async () => {
    const s = appState();
    s.status.assistants = 1;
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-assistant]")).toBeTruthy());
    expect(container.querySelector("[data-assistant]").textContent).toContain("Assistant connecté");
  });

  it("désactive les outils sans projet ouvert", async () => {
    const s = appState();
    s.status.project = null;
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "rail" });
    await waitFor(() => expect(container.querySelector("[data-tool=wall]")).toBeTruthy());
    expect(container.querySelector("[data-tool=wall]").disabled).toBe(true);
  });
});

describe("inspecteur", () => {
  it("construit les champs du schéma et appelle la commande *.update (REQ-05, REQ-06)", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("form[data-command='wall.update']")).toBeTruthy());
    expect(screen.getByText("Épaisseur (mm)")).toBeTruthy();
    expect(screen.getByText("Hauteur (mm)")).toBeTruthy();
    const thickness = container.querySelector("[data-field=thickness] input");
    expect(thickness.value).toBe("200");
    await fireEvent.change(thickness, { target: { value: "300" } });
    expect(backend.calls).toContainEqual(["ui_set_property", { field: "thickness", value: 300 }]);
    const align = container.querySelector("[data-field=alignment] select");
    expect([...align.options].map((o) => o.textContent)).toEqual(["Axe", "Face gauche", "Face droite"]);
    await fireEvent.change(align, { target: { value: "2" } });
    expect(backend.calls).toContainEqual(["ui_set_property", { field: "alignment", value: "right" }]);
    const startY = container.querySelectorAll("[data-field=start] input")[1];
    await fireEvent.change(startY, { target: { value: "150" } });
    expect(backend.calls).toContainEqual(["ui_set_property", { field: "start", value: [0, 150] }]);
  });

  it("signale un toit dessiné autrement que réglé et dit quoi faire (S15.1)", async () => {
    // Un toit choisi n'a pas de formulaire dans l'inspecteur.
    const s = appState({ inspector: null });
    const roof_id = "11111111-2222-4333-8444-555555555555";
    s.levels.roof = {
      available: true,
      shown: false,
      notices: [{ roof_id, level_name: "Étage", selected: true, warnings: ["roof_simplified", "roof_sides_ignored"] }],
    };
    const b = fakeBackend(s);
    setBackend(b);
    const side = render(App, { panel: "side" });
    await waitFor(() => expect(side.container.querySelectorAll("[data-roof-notice]")).toHaveLength(1));
    expect(side.container.querySelector("[data-roof-notice]").dataset.roofNotice).toBe("levels-notice-roof-sides-ignored");
    expect(side.container.querySelector(".inspector").textContent).not.toContain("Cet objet n'a pas de propriété");
    const bar = render(App, { panel: "status" });
    await waitFor(() => expect(bar.container.querySelector("[data-roof-alert]")).toBeTruthy());
    await fireEvent.click(bar.container.querySelector("[data-roof-alert]"));
    const input = { object_ids: [roof_id], mode: "replace" };
    await waitFor(() => expect(b.calls).toContainEqual(["ui_call", { command: "selection.set", args: input }]));
    await waitFor(() => expect(b.calls.some(([, x]) => x?.command === "ui.layout.set")).toBe(true));
  });

  it("nomme la fenêtre que cache un toit d'annexe et la montre (S15.15)", async () => {
    const s = appState({ inspector: null });
    const hidden = { opening_id: "O1", wall_id: "W1", level_id: "L2", level_name: "Étage", width_mm: 1000, height_mm: 900 };
    s.levels.roof = {
      available: true,
      shown: false,
      notices: [{ roof_id: "R1", level_name: "RDC", selected: true, warnings: ["roof_hides_opening"], hidden_openings: [hidden] }],
    };
    const b = fakeBackend(s);
    setBackend(b);
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-hidden-opening]")).toBeTruthy());
    const button = container.querySelector("[data-hidden-opening]");
    expect(button.textContent).toBe("levels-notice-hidden-opening");
    await fireEvent.click(button);
    const args = { object_ids: ["O1"], mode: "replace" };
    await waitFor(() => expect(b.calls).toContainEqual(["ui_call", { command: "selection.set", args }]));
  });

  it("signale les éléments restés dans un doublage et mène au panneau Conformité", async () => {
    const s = appState();
    s.levels.off_face = 3;
    const b = fakeBackend(s);
    setBackend(b);
    const bar = render(App, { panel: "status" });
    await waitFor(() => expect(bar.container.querySelector("[data-off-face-alert]")).toBeTruthy());
    await fireEvent.click(bar.container.querySelector("[data-off-face-alert]"));
    const layout = () => b.calls.find(([, x]) => x?.command === "ui.layout.set")?.[1].args;
    await waitFor(() => expect(JSON.stringify(layout())).toContain('"checks"'));
    setBackend(fakeBackend(appState()));
    const none = render(App, { panel: "status" });
    await waitFor(() => expect(none.container.querySelector("[data-saved]")).toBeTruthy());
    expect(none.container.querySelector("[data-off-face-alert]")).toBeNull();
    expect(none.container.querySelector("[data-above-wall-alert]")).toBeNull();
  });

  it("signale les ouvertures plus hautes que leur mur et mène au panneau Conformité", async () => {
    const s = appState();
    s.levels.above_wall = 1;
    const b = fakeBackend(s);
    setBackend(b);
    const bar = render(App, { panel: "status" });
    await waitFor(() => expect(bar.container.querySelector("[data-above-wall-alert]")).toBeTruthy());
    await fireEvent.click(bar.container.querySelector("[data-above-wall-alert]"));
    const layout = () => b.calls.find(([, x]) => x?.command === "ui.layout.set")?.[1].args;
    await waitFor(() => expect(JSON.stringify(layout())).toContain('"checks"'));
  });

  it("sans sélection, l'inspecteur le dit (REQ-07)", async () => {
    setBackend(fakeBackend(appState({ inspector: null, selection_count: 0 })));
    render(App, { panel: "side" });
    await waitFor(() => expect(screen.getByText("Aucun objet sélectionné.")).toBeTruthy());
  });
});

describe("journal et barre d'état", () => {
  it("le journal montre commande et origine (REQ-04)", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector(".summary[data-command='wall.create']")).toBeTruthy());
    // S24.25/REQ-08 : le résumé se lit, le nom de la commande est dans l'infobulle.
    expect(container.querySelector("[data-command='wall.create']").title).toBe("wall.create");
    expect(container.querySelector(".op").textContent).not.toContain("wall.create");
    expect(container.textContent).toContain("assistant");
  });

  it("barre d'état : projet, état d'enregistrement, échelle (REQ-02)", async () => {
    const { container } = render(App, { panel: "status" });
    await waitFor(() => expect(container.querySelector("[data-project]")).toBeTruthy());
    expect(container.textContent).toContain("Maison");
    expect(container.textContent).toContain("Modifié");
    expect(container.textContent).toContain("Échelle 1:50");
    expect(container.textContent).toContain("3 commande(s)");
  });

  it("textes dans la langue fournie par l'application (REQ-10)", async () => {
    const s = appState({ lang: "en" });
    s.strings = { ...s.strings, "tool-wall": "Wall", "status-saved": "Saved" };
    s.status.modified = false;
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "status" });
    await waitFor(() => expect(container.textContent).toContain("Saved"));
  });
});

describe("bibliothèque (S14.4)", () => {
  it("montre les objets de la catégorie avec leur vignette, cherche, et choisit l'outil de pose", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-item=sofa-3]")).toBeTruthy());
    expect(container.querySelector("[data-item=wc]")).toBeNull();
    // Vignette en volume (S14.21) : PNG de 64 px demandé à library.thumbnail.
    await waitFor(() =>
      expect(container.querySelector("[data-item=sofa-3] img").getAttribute("src")).toBe("data:image/png;base64,PNG64"),
    );
    expect(backend.calls).toContainEqual(["ui_thumbnail", { itemId: "sofa-3", size: 64 }]);
    const category = container.querySelector("[data-library-category]");
    expect([...category.options].map((o) => o.textContent)).toEqual(["Séjour (2)", "Salle de bains (1)"]);
    await fireEvent.change(category, { target: { value: "bathroom" } });
    await waitFor(() => expect(container.querySelector("[data-item=wc]")).toBeTruthy());
    expect(backend.calls).toContainEqual(["ui_library", { query: null, category: "bathroom" }]);
    const search = container.querySelector("[data-library-search]");
    await fireEvent.input(search, { target: { value: "fauteuil" } });
    await waitFor(() => expect(container.querySelector("[data-item=armchair]")).toBeTruthy());
    expect(container.querySelector("[data-item=wc]")).toBeNull();
    await fireEvent.click(container.querySelector("[data-item=armchair]"));
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "place:armchair" }]);
  });

  it("agrandit la vignette en volume à 128 px au survol (S14.21)", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-thumb=sofa-3][data-volume=png]")).toBeTruthy());
    await fireEvent.mouseEnter(container.querySelector("[data-thumb=sofa-3]"));
    await waitFor(() => expect(container.querySelector("[data-thumb=sofa-3] [data-thumb-large]")).toBeTruthy());
    expect(container.querySelector("[data-thumb-large]").getAttribute("src")).toBe("data:image/png;base64,PNG128");
    await fireEvent.mouseLeave(container.querySelector("[data-thumb=sofa-3]"));
    expect(container.querySelector("[data-thumb-large]")).toBeNull();
  });

  it("dit quand rien ne correspond", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-item=sofa-3]")).toBeTruthy());
    await fireEvent.input(container.querySelector("[data-library-search]"), { target: { value: "zzz" } });
    await waitFor(() => expect(screen.getByText("Aucun objet trouvé.")).toBeTruthy());
  });

  it("affiche l'aide de l'outil de pose", async () => {
    setBackend(fakeBackend(appState({ status: { ...appState().status, tool: "place" } })));
    const { container } = render(App, { panel: "commandbar" });
    await waitFor(() => expect(container.querySelector("[data-hint=place]")).toBeTruthy());
  });
});

describe("modes simple et avancé (S14.3)", () => {
  it("montre seulement les outils du profil et bascule de mode (REQ-01, REQ-03)", async () => {
    const s = appState();
    s.status.mode = "simple";
    s.status.tools = ["select", "place"];
    const b = fakeBackend(s);
    setBackend(b);
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-mode=simple]")).toBeTruthy());
    const modes = [...container.querySelectorAll("[data-set-mode]")];
    expect(modes.map((m) => [m.textContent.trim(), m.getAttribute("aria-pressed")])).toEqual([["Simple", "true"], ["Avancé", "false"]]);
    // Le mode en cours ne se redemande pas.
    await fireEvent.click(modes[0]);
    expect(b.calls.some(([c]) => c === "ui_set_mode")).toBe(false);
    await fireEvent.click(modes[1]);
    expect(b.calls).toContainEqual(["ui_set_mode", { mode: "advanced" }]);
  });

  it("affiche le repère des paramètres avancés modifiés (REQ-09)", async () => {
    const s = appState();
    s.inspector = { ...s.inspector, advanced_hint: true, fields: s.inspector.fields.filter((f) => f.name !== "alignment") };
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-advanced-hint]")).toBeTruthy());
    expect(container.querySelector("[data-field=alignment]")).toBeNull();
    expect(container.querySelector("[data-advanced-hint]").textContent).toContain("Paramètres avancés");
  });

  it("dit sous le champ d'où vient sa valeur", async () => {
    const s = appState();
    const [first, ...rest] = s.inspector.fields.filter((f) => f.kind === "number");
    const note = "inspector-note-dormer-height-auto";
    s.inspector = { ...s.inspector, fields: [{ ...first, note }, ...rest] };
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-field-note]")).toBeTruthy());
    const notes = container.querySelectorAll("[data-field-note]");
    expect(notes).toHaveLength(1);
    expect(notes[0].textContent).toBe("Automatique : suit la fenêtre. Une valeur saisie la fixe.");
    const input = container.querySelector(`[data-field="${first.name}"] input`);
    expect(input.getAttribute("aria-describedby")).toBe(notes[0].id);
  });

  it("pas de repère quand rien n'est masqué", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("form[data-command='wall.update']")).toBeTruthy());
    expect(container.querySelector("[data-advanced-hint]")).toBeNull();
  });
});

describe("mes blocs (S14.5)", () => {
  it("liste les blocs, pose un bloc et enregistre la sélection", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-library-tab=blocks]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-library-tab=blocks]"));
    await waitFor(() => expect(container.querySelector("[data-block=B1]")).toBeTruthy());
    expect(container.querySelector("[data-block=B1]").textContent).toContain("Salle d'eau type");
    await fireEvent.click(container.querySelector("[data-block=B1]"));
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "block:B1" }]);
    const name = container.querySelector("[data-block-name]");
    await fireEvent.input(name, { target: { value: "Cuisine type" } });
    await fireEvent.submit(container.querySelector("[data-block-save]"));
    await waitFor(() => expect(backend.calls).toContainEqual(["ui_save_block", { name: "Cuisine type" }]));
  });

  it("n'enregistre rien sans sélection", async () => {
    const s = appState();
    s.selection_count = 0;
    setBackend(fakeBackend(s));
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("[data-library-tab=blocks]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-library-tab=blocks]"));
    await waitFor(() => expect(container.querySelector("[data-block-name]")).toBeTruthy());
    expect(container.querySelector("[data-block-name]").disabled).toBe(true);
  });
});
