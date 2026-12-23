// S25.1 : écran d'accueil (récents, gabarits) et nouveau projet guidé, sans projet ouvert.
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend } from "./fixtures.js";

const home = {
  open: false,
  recent: [
    { path: "/p/maison.plancraft", name: "Maison", opened_at: "2026-12-19T10:00:00Z", exists: true, thumbnail: "iVBORw0KGgo=" },
    { path: "/p/parti.plancraft", name: "Parti", opened_at: "2026-12-18T10:00:00Z", exists: false },
  ],
  templates: [
    { template_id: "maison-individuelle", name: "Maison individuelle", source: "builtin" },
    { template_id: "mon-modele", name: "Mon modèle", source: "user" },
  ],
  countries: ["BE", "FR"],
  defaults: { country: "BE", units: { length: "centimeter", area: "square_meter" }, levels: { count: 1, basement: false } },
};

function backend(project = null) {
  const state = appState();
  state.status = { ...state.status, project };
  const b = fakeBackend(state);
  const call = b.call;
  b.call = async (cmd, args) => {
    if (cmd === "ui_home") {
      b.calls.push([cmd, args]);
      return home;
    }
    if (cmd === "ui_create_project" || cmd === "ui_forget_recent" || cmd === "ui_open_recent") {
      b.calls.push([cmd, args]);
      return null;
    }
    return call(cmd, args);
  };
  return b;
}

async function shown(b) {
  setBackend(b);
  const r = render(App, { panel: "home" });
  await waitFor(() => expect(r.container.querySelector("[data-home]")).toBeTruthy());
  return r.container;
}

describe("écran d'accueil", () => {
  it("monté seulement sans projet ouvert (REQ-01)", async () => {
    setBackend(backend("Maison"));
    const { container } = render(App, { panel: "home" });
    await waitFor(() => expect(container.querySelector("[data-panel=home]")).toBeTruthy());
    expect(container.querySelector("[data-home]")).toBeNull();
  });

  it("récents avec vignette ; fichier disparu grisé avec Oublier (REQ-02, REQ-04, REQ-05, REQ-06)", async () => {
    const b = backend();
    const c = await shown(b);
    const items = [...c.querySelectorAll("[data-recent]")];
    expect(items.map((i) => i.dataset.recent)).toEqual(["/p/maison.plancraft", "/p/parti.plancraft"]);
    expect(items[0].querySelector("img").getAttribute("src")).toBe("data:image/png;base64,iVBORw0KGgo=");
    expect(items[0].querySelector("[data-recent-forget]")).toBeNull();
    expect(items[1].classList.contains("missing")).toBe(true);
    expect(items[1].querySelector("button.open").disabled).toBe(true);
    await fireEvent.click(items[1].querySelector("[data-recent-forget]"));
    expect(b.calls).toContainEqual(["ui_forget_recent", { path: "/p/parti.plancraft" }]);
    await fireEvent.click(items[0].querySelector("button.open"));
    expect(b.calls).toContainEqual(["ui_open_recent", { path: "/p/maison.plancraft" }]);
  });

  it("gabarits fournis et de l'utilisateur (REQ-07)", async () => {
    const c = await shown(backend());
    const ids = [...c.querySelectorAll("[data-home-template]")].map((e) => e.dataset.homeTemplate);
    expect(ids).toEqual(["maison-individuelle", "mon-modele"]);
  });

  it("assistant : nom, pays, gabarit puis options, prérempli depuis les préférences (REQ-08, REQ-10, REQ-12)", async () => {
    const b = backend();
    const c = await shown(b);
    await fireEvent.click(c.querySelector("[data-home-new]"));
    const wizard = () => c.querySelector("[data-newproject]");
    expect(wizard().dataset.step).toBe("name");
    // REQ-12 : nom vide, Créer et Suivant inactifs, motif affiché.
    expect(c.querySelector("[data-newproject-create]").disabled).toBe(true);
    expect(c.querySelector("[data-newproject-next]").disabled).toBe(true);
    expect(c.querySelector("[data-newproject-reason]")).toBeTruthy();
    const name = c.querySelector("[data-newproject-name]");
    await fireEvent.input(name, { target: { value: "Essai" } });
    expect(c.querySelector("[data-newproject-reason]")).toBeNull();
    expect(c.querySelector("[data-newproject-create]").disabled).toBe(false);
    // Entrée : étape suivante.
    await fireEvent.keyDown(name, { key: "Enter" });
    expect(wizard().dataset.step).toBe("country");
    expect(c.querySelector("[data-newproject-country]").value).toBe("BE");
    await fireEvent.click(c.querySelector("[data-newproject-next]"));
    expect(wizard().dataset.step).toBe("template");
    await fireEvent.click(c.querySelector("[data-template=mon-modele] input"));
    await fireEvent.click(c.querySelector("[data-newproject-next]"));
    expect(wizard().dataset.step).toBe("options");
    expect(c.querySelector("[data-newproject-length]").value).toBe("centimeter");
    const levels = c.querySelector("[data-newproject-levels]");
    await fireEvent.input(levels, { target: { value: "2" } });
    await fireEvent.click(c.querySelector("[data-newproject-basement]"));
    await fireEvent.click(c.querySelector("[data-newproject-create]"));
    await waitFor(() =>
      expect(b.calls).toContainEqual([
        "ui_create_project",
        {
          answers: {
            name: "Essai",
            country: "BE",
            template_id: "mon-modele",
            units: { length: "centimeter", area: "square_meter" },
            levels: { count: 2, basement: true },
          },
        },
      ]),
    );
  });

  it("Échap revient à l'accueil", async () => {
    const c = await shown(backend());
    await fireEvent.click(c.querySelector("[data-home-new]"));
    await fireEvent.keyDown(c.querySelector("[data-newproject-name]"), { key: "Escape" });
    expect(c.querySelector("[data-newproject]")).toBeNull();
    expect(c.querySelector("[data-home]")).toBeTruthy();
  });
});
