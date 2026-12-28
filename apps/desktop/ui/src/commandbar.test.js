// S14.10 : barre de commande. La barre de l'outil Cloison vient de `commandbar.generated.json`,
// tenu à jour par un test Rust (schéma réel de `partition.create`, textes fr et en).
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, palettes } from "./fixtures.js";
import generated from "./commandbar.generated.json";
import { search } from "../../../shared/ui/commandbar/commandbar.js";
import { translator } from "./lib/i18n.js";

function mount(lang = "fr", bar = generated[lang].bar, backendOver = {}) {
  const state = appState({
    lang,
    strings: { ...appState().strings, ...generated[lang].strings },
  });
  state.status = { ...state.status, tool: bar.tool, command_bar: bar };
  const backend = fakeBackend(state);
  const call = backend.call;
  backend.call = async (cmd, args) => (backendOver[cmd] ? backendOver[cmd](args, backend) : call(cmd, args));
  setBackend(backend);
  return { ...render(App, { panel: "commandbar" }), backend, state };
}

const field = (name, kind, value, description = "") => ({
  name, kind, value, description, minimum: null, maximum: null, exclusive_minimum: false, editable: true, choices: [],
});

describe("barre de commande (S14.10)", () => {
  it("montre la pastille, le nom traduit, les paramètres et la commande (REQ-01)", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-chip=tool]")).toBeTruthy());
    expect(container.querySelector("[data-chip=tool] [data-icon=partition] svg")).toBeTruthy();
    expect(container.querySelector("[data-name]").textContent).toBe("Cloison");
    expect(container.querySelector("[data-field=height]")).toBeTruthy();
    expect(container.querySelector("[data-command]").textContent).toBe("partition.create");
  });

  it("construit une pastille par paramètre du schéma, sans code d'outil (REQ-02)", async () => {
    const bar = {
      tool: "test", command: "test.three", lengths: ["a"], display: {}, hidden: 0, drawing: false, typed: "",
      fields: [field("a", "number", 1, "A en mm"), field("b", "integer", 2), field("c", "boolean", true)],
    };
    const { container } = mount("fr", bar);
    await waitFor(() => expect(container.querySelector("[data-field]")).toBeTruthy());
    expect([...container.querySelectorAll("[data-field]")].map((n) => n.dataset.field)).toEqual(["a", "b", "c"]);
  });

  it("envoie la valeur saisie à l'application, qui la valide (REQ-03)", async () => {
    const { container, backend } = mount();
    await waitFor(() => expect(container.querySelector("[data-field=height] input")).toBeTruthy());
    const input = container.querySelector("[data-field=height] input");
    input.value = "2,40 m";
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(backend.calls).toContainEqual(["ui_set_tool_param", { name: "height", value: "2,40 m" }]);
  });

  it("garde l'ancienne valeur et affiche l'erreur traduite si le schéma refuse (REQ-04)", async () => {
    const bar = { ...generated.fr.bar, display: { height: "250,0 cm" },
      fields: generated.fr.bar.fields.map((f) => (f.name === "height" ? { ...f, value: 2500 } : f)) };
    const { container } = mount("fr", bar, {
      ui_set_tool_param: async () => {
        throw new Error("Entrée invalide : « height » doit être un nombre.");
      },
    });
    await waitFor(() => expect(container.querySelector("[data-field=height] input")).toBeTruthy());
    const input = container.querySelector("[data-field=height] input");
    input.value = "abc";
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(container.querySelector("[role=alert]")).toBeTruthy());
    expect(container.querySelector("[role=alert]").textContent).toContain("height");
    expect(input.value).toBe("250,0 cm");
  });

  it("montre l'erreur hors de la bande qui défile, et l'oublie avec un autre outil (REQ-04)", async () => {
    const refuse = { ui_set_tool_param: async () => Promise.reject(new Error("Entrée invalide.")) };
    const { container, state } = mount("fr", generated.fr.bar, refuse);
    await waitFor(() => expect(container.querySelector("[data-field=height] input")).toBeTruthy());
    const input = container.querySelector("[data-field=height] input");
    input.value = "abc";
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(container.querySelector("[role=alert]")).toBeTruthy());
    expect(container.querySelector(".flow [role=alert]")).toBeNull();
    state.status = { ...state.status, tool: "select", command_bar: null };
    await fireEvent.click(container.querySelector("button[data-tool=select]"));
    await waitFor(() => expect(container.querySelector("[data-active-tool]")).toBeNull());
    expect(container.querySelector("[role=alert]")).toBeNull();
  });

  it("montre l'unité dans le champ vide, jamais « (mm) » dans le nom d'une longueur", async () => {
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-field=height] input")).toBeTruthy());
    const height = container.querySelector("[data-field=height]");
    expect(height.querySelector("input").placeholder).toBe("270,0 cm");
    expect(height.textContent).not.toContain("mm");
    for (const name of ["height", "snap"]) {
      expect(container.querySelector(`[data-field=${name}]`).title).not.toContain("en mm");
    }
  });

  it("au clavier : fermer l'erreur rend le champ refusé, Échap referme la recherche vide", async () => {
    const refuse = { ui_set_tool_param: async () => Promise.reject(new Error("Entrée invalide.")) };
    const { container } = mount("fr", generated.fr.bar, refuse);
    await waitFor(() => expect(container.querySelector("[data-field=height] input")).toBeTruthy());
    const input = container.querySelector("[data-field=height] input");
    input.value = "abc";
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(container.querySelector("[data-error-close]")).toBeTruthy());
    container.querySelector("[data-error-close]").focus();
    await fireEvent.click(container.querySelector("[data-error-close]"));
    await waitFor(() => expect(document.activeElement).toBe(input));
    const search = container.querySelector("input[type=search]");
    search.focus();
    await fireEvent.input(search, { target: { value: "mu" } });
    await fireEvent.keyDown(search, { key: "Escape" });
    expect(search.value).toBe("");
    expect(document.activeElement).toBe(search);
    await fireEvent.keyDown(search, { key: "Escape" });
    expect(document.activeElement).not.toBe(search);
  });

  it("montre d'abord la longueur du tracé, puis l'épaisseur et la hauteur", async () => {
    const fields = ["alignment", "closed", "height", "snap", "thickness"].map((n) => field(n, "number", 1));
    const { container } = mount("fr", { ...generated.fr.bar, fields, lengths: ["height", "snap", "thickness"], drawing: true });
    await waitFor(() => expect(container.querySelector("[data-length]")).toBeTruthy());
    const shown = [...container.querySelectorAll(".params > label")].map((n) => n.dataset.field ?? "longueur");
    expect(shown).toEqual(["longueur", "thickness", "height", "snap", "alignment", "closed"]);
  });

  it("applique une longueur tapée au segment en cours (REQ-05)", async () => {
    const { container, backend } = mount("fr", { ...generated.fr.bar, drawing: true });
    await waitFor(() => expect(container.querySelector("[data-length] input")).toBeTruthy());
    const input = container.querySelector("[data-length] input");
    await fireEvent.input(input, { target: { value: "2,57" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(backend.calls).toContainEqual(["ui_type_length", { text: "2,57" }]);
  });

  it("propose les commandes dont le nom ou le libellé commence par la saisie (REQ-06)", async () => {
    const t = translator({ ...appState().strings, ...generated.fr.strings });
    const found = search(palettes.advanced, t, "por");
    expect(found.map((f) => f.command)).toContain("door.place");
    expect(search(palettes.advanced, t, "wall.").map((f) => f.tool)).toEqual(["wall", "wall-split", "wall-join", "wall-extend", "wall-offset"]);
    expect(search(palettes.advanced, t, "")).toEqual([]);

    const { container, backend } = mount();
    await waitFor(() => expect(container.querySelector("input[type=search]")).toBeTruthy());
    const box = container.querySelector("input[type=search]");
    await fireEvent.input(box, { target: { value: "mu" } });
    await waitFor(() => expect(container.querySelector("[data-found=wall]")).toBeTruthy());
    expect(container.querySelector("[data-found=wall] code").textContent).toBe("wall.create");
    await fireEvent.click(container.querySelector("[data-found=wall]"));
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "wall" }]);
  });

  it("affiche le nom de commande du registre, sans traduction (REQ-09)", async () => {
    const { container } = mount("en");
    await waitFor(() => expect(container.querySelector("[data-name]")).toBeTruthy());
    expect(container.querySelector("[data-name]").textContent).toBe("Partition");
    expect(container.querySelector("[data-command]").textContent).toBe("partition.create");
    expect(generated.fr.bar.command).toBe(generated.en.bar.command);
  });

  it("Échap dans la longueur quitte l'outil", async () => {
    const { container, backend } = mount("fr", { ...generated.fr.bar, drawing: true });
    await waitFor(() => expect(container.querySelector("[data-length] input")).toBeTruthy());
    await fireEvent.keyDown(container.querySelector("[data-length] input"), { key: "Escape" });
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "select" }]);
  });
});

describe("outils exécutés d'un geste (plan de travail, crédence, découpe, toiture)", () => {
  const applyBar = (apply) => ({
    tool: "worktop", command: "kitchen.worktop.create", icon: "worktop", trade: "kitchen_bath",
    lengths: ["thickness_mm"], display: {}, hidden: 0, drawing: false, typed: "", apply,
    fields: [field("thickness_mm", "number", null, "Épaisseur en mm")],
  });

  it("propose Appliquer quand l'outil agit sur la sélection", async () => {
    const { container, backend } = mount("fr", applyBar(true));
    await waitFor(() => expect(container.querySelector("[data-apply]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-apply]"));
    expect(backend.calls.some(([c]) => c === "ui_apply_tool")).toBe(true);
  });

  it("indique de cliquer dans la vue quand l'outil pose un point", async () => {
    const { container } = mount("fr", { ...applyBar(false), tool: "cutout", command: "kitchen.cutout.add" });
    await waitFor(() => expect(container.querySelector("[data-place-hint]")).toBeTruthy());
    expect(container.querySelector("[data-apply]")).toBeNull();
  });
});

describe("tracé point à point (S14.15)", () => {
  const wallBar = { ...generated.fr.bar, drawing: true, typed: "", finish: true };

  it("montre Terminer, qui finit le tracé avec la longueur tapée", async () => {
    const { container, backend } = mount("fr", wallBar);
    await waitFor(() => expect(container.querySelector("[data-finish]")).toBeTruthy());
    await fireEvent.input(container.querySelector("[data-length] input"), { target: { value: "260" } });
    await fireEvent.click(container.querySelector("[data-finish]"));
    await waitFor(() => expect(backend.calls.some(([c]) => c === "ui_apply_tool")).toBe(true));
    const names = backend.calls.map(([c]) => c);
    expect(names.indexOf("ui_type_length")).toBeLessThan(names.indexOf("ui_apply_tool"));
  });
});

describe("croquis reconnu (S14.16)", () => {
  const sketchBar = {
    tool: "sketch", command: "sketch.recognize", icon: "pencil", trade: "structure", lengths: [], display: {},
    hidden: 0, drawing: true, typed: "", apply: true, length: "257 cm", hint: "sketch-hint-check", fields: [],
  };

  it("montre la longueur proposée, Valider et Refaire", async () => {
    const { container, backend } = mount("fr", sketchBar);
    await waitFor(() => expect(container.querySelector("[data-accept]")).toBeTruthy());
    expect(container.querySelector("[data-length] input").placeholder).toBe("257 cm");
    expect(container.querySelector("[data-apply]")).toBeNull();
    await fireEvent.click(container.querySelector("[data-redo]"));
    expect(backend.calls).toContainEqual(["ui_key", { key: "Escape" }]);
    expect(backend.calls.some(([c]) => c === "ui_apply_tool")).toBe(false);
  });

  it("valide avec la longueur tapée, même sans Entrée", async () => {
    const { container, backend } = mount("fr", sketchBar);
    await waitFor(() => expect(container.querySelector("[data-accept]")).toBeTruthy());
    await fireEvent.input(container.querySelector("[data-length] input"), { target: { value: "260" } });
    await fireEvent.click(container.querySelector("[data-accept]"));
    await waitFor(() => expect(backend.calls.some(([c]) => c === "ui_apply_tool")).toBe(true));
    const names = backend.calls.map(([c]) => c);
    expect(names.indexOf("ui_type_length")).toBeLessThan(names.indexOf("ui_apply_tool"));
    expect(backend.calls).toContainEqual(["ui_type_length", { text: "260" }]);
  });
});
