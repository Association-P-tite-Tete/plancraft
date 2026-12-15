// S14.1 : panneaux de l'application, pilotés avec un moteur factice (REQ-02, REQ-04 à REQ-07,
// REQ-10, REQ-14).
import { describe, it, expect, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

let backend;
beforeEach(() => {
  backend = fakeBackend(appState());
  setBackend(backend);
});

describe("barre d'outils", () => {
  it("montre les outils, le sélecteur de niveau, et lance l'outil Mur (REQ-02, REQ-04)", async () => {
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-tool=wall]")).toBeTruthy());
    const select = container.querySelector("[data-level]");
    expect(select.value).toBe("L1");
    expect([...select.options].map((o) => o.textContent)).toEqual(["Rez-de-chaussée", "Étage"]);
    await fireEvent.click(container.querySelector("[data-tool=wall]"));
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "wall" }]);
    await fireEvent.change(select, { target: { value: "L0" } });
    expect(backend.calls).toContainEqual(["ui_set_level", { levelId: "L0" }]);
    await fireEvent.click(container.querySelector("[data-action=undo]"));
    expect(backend.calls).toContainEqual(["ui_action", { name: "undo" }]);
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
    const { container } = render(App, { panel: "toolbar" });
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

  it("sans sélection, l'inspecteur le dit (REQ-07)", async () => {
    setBackend(fakeBackend(appState({ inspector: null, selection_count: 0 })));
    render(App, { panel: "side" });
    await waitFor(() => expect(screen.getByText("Aucun objet sélectionné.")).toBeTruthy());
  });
});

describe("journal et barre d'état", () => {
  it("le journal montre commande et origine (REQ-04)", async () => {
    const { container } = render(App, { panel: "side" });
    await waitFor(() => expect(container.querySelector("code[data-command='wall.create']")).toBeTruthy());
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
