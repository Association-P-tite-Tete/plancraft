// S14.14 : clavier et liste des objets, pilotés avec un moteur factice.
import { describe, it, expect, vi } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import OutlinePanel from "../../../shared/ui/outline/OutlinePanel.svelte";
import { categories, move, objectLabel } from "../../../shared/ui/outline/outline.js";
import { firstFocusable, keptByControl, nextRegion, viewKey } from "../../../shared/ui/a11y/keys.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, strings } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const t = translator({
  ...strings,
  "inspector-category-wall": "Mur",
  "inspector-category-room": "Pièce",
  "a11y-outline-size": "{ $size } mm",
});

const key = (name, over = {}) => ({ key: name, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...over });

describe("touches et zones (REQ-01)", () => {
  it("passe à la vue les flèches, les touches nommées et les caractères seulement", () => {
    expect(viewKey(key("ArrowLeft"))).toBe("ArrowLeft");
    expect(viewKey(key("ArrowLeft", { shiftKey: true }))).toBe("Shift+ArrowLeft");
    expect(viewKey(key("4"))).toBe("4");
    expect(viewKey(key(" "))).toBe(" ");
    for (const k of ["Tab", "Shift", "F6", "Home"]) expect(viewKey(key(k))).toBeNull();
    expect(viewKey(key("c", { ctrlKey: true }))).toBeNull();
    expect(["Enter", " ", "ArrowUp"].every((k) => keptByControl(key(k)))).toBe(true);
    expect(keptByControl(key("Escape"))).toBe(false);
    // Une lettre reste à la liste qui a le focus ; un bouton la laisse à la vue (S14.9/REQ-04).
    const on = (role) => ({ closest: (sel) => (sel.includes(`"${role}"`) ? {} : null) });
    expect(keptByControl(key("m"), on("listbox"))).toBe(true);
    expect(keptByControl(key("m"), on("button"))).toBe(false);
  });

  it("F6 fait le tour des zones et saute celles sans élément actif", () => {
    document.body.innerHTML =
      '<div id="a"><button id="a1"></button></div><div id="b"><button disabled></button></div>' +
      '<div id="c"><button id="c1"></button><div id="c2" tabindex="0" data-region-focus></div></div>';
    const $ = (id) => document.getElementById(id);
    const regions = [$("a"), $("b"), $("c")];
    expect(nextRegion(regions, document.body)).toBe($("a1"));
    expect(nextRegion(regions, $("a1"))).toBe($("c2"));
    expect(nextRegion(regions, $("c1"))).toBe($("a1"));
    expect(nextRegion(regions, $("a1"), true)).toBe($("c2"));
    expect(nextRegion([$("b")], document.body)).toBeNull();
    expect(firstFocusable(null)).toBeNull();
    document.body.innerHTML = "";
  });

  it("relais clavier de la vue du bureau : nommé, il passe chaque touche à l'application", async () => {
    const backend = fakeBackend(appState());
    setBackend(backend);
    const { container } = render(App, { panel: "views", viewKeys: true });
    await waitFor(() => expect(container.querySelector("[data-view-keys]")).toBeTruthy());
    const relay = container.querySelector("[data-view-keys]");
    expect(relay.getAttribute("role")).toBe("application");
    expect(relay.getAttribute("aria-label")).toBeTruthy();
    await fireEvent.keyDown(relay, { key: "ArrowRight", shiftKey: true });
    await fireEvent.keyDown(relay, { key: " " });
    await fireEvent.keyDown(relay, { key: "Tab" });
    expect(backend.calls.filter(([c]) => c === "ui_key").map(([, a]) => a.key)).toEqual(["Shift+ArrowRight", " "]);
    // Dans le navigateur, le canevas prend le focus lui-même.
    const web = render(App, { panel: "views" });
    await waitFor(() => expect(web.container.querySelector("[data-view-tabs]")).toBeTruthy());
    expect(web.container.querySelector("[data-view-keys]")).toBeNull();
  });
});

describe("texte agrandi (REQ-06)", () => {
  it("la molette fait défiler en largeur une barre qui dépasse", async () => {
    setBackend(fakeBackend(appState()));
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector(".panel.toolbar button")).toBeTruthy());
    const band = container.querySelector(".panel.toolbar");
    await fireEvent.wheel(band.querySelector("button"), { deltaY: 40 });
    expect(band.scrollLeft).toBe(0);
    Object.defineProperties(band, { scrollWidth: { value: 900 }, clientWidth: { value: 400 } });
    await fireEvent.wheel(band.querySelector("button"), { deltaY: 40 });
    expect(band.scrollLeft).toBe(40);
  });
});

describe("liste des objets (REQ-08)", () => {
  it("libellé, catégories et déplacement", () => {
    expect(objectLabel(t, { category: "wall", props: { length: 4200.4 } }, "fr").replace(/\s/g, " ")).toBe("Mur · 4 200 mm");
    expect(objectLabel(t, { category: "room", props: { name: "Cuisine" } }, "fr")).toBe("Pièce · Cuisine");
    expect(categories({ wall: 4, door: 0 })).toEqual([{ id: "wall", count: 4 }]);
    expect(move("ArrowDown", 0, 3)).toBe(1);
    expect(move("ArrowDown", 2, 3)).toBe(2);
    expect(move("End", 0, 3)).toBe(2);
    expect(move("a", 0, 3)).toBeNull();
    expect(move("ArrowDown", 0, 0)).toBeNull();
  });

  it("charge le niveau actif, pagine, choisit et ajoute au clavier", async () => {
    const objects = ["A", "B", "C"].map((id) => ({ id, short_id: id, category: "wall", props: {} }));
    const calls = [];
    let selected = [];
    setBackend({
      ...fakeBackend(appState()),
      call: async (cmd, { command, args } = {}) => {
        if (cmd !== "ui_call") return null;
        calls.push([command, args]);
        if (command === "selection.get") return { object_ids: selected };
        if (command === "selection.set") {
          selected = args.mode === "toggle" ? [...selected, ...args.object_ids] : args.object_ids;
          return { object_ids: selected };
        }
        if (args.cursor) return { objects: [objects[2]], levels: [] };
        return { objects: objects.slice(0, 2), levels: [{ counts: { wall: 3 } }], next_cursor: "2" };
      },
    });
    const run = vi.fn(async (p) => { await p; });
    const { container } = render(OutlinePanel, { state: appState(), t, run });
    await waitFor(() => expect(container.querySelectorAll("[role=option]")).toHaveLength(2));
    expect(calls.find(([c]) => c === "project.describe")[1].level_ids).toEqual(["L1"]);
    await fireEvent.click(container.querySelector("[data-outline-more]"));
    await waitFor(() => expect(container.querySelectorAll("[role=option]")).toHaveLength(3));
    expect(container.querySelector("[data-outline-more]")).toBeNull();

    const list = container.querySelector("[data-outline-list]");
    await fireEvent.keyDown(list, { key: "ArrowDown" });
    expect(list.getAttribute("aria-activedescendant")).toBe("outline-B");
    await fireEvent.keyDown(list, { key: "Enter" });
    await waitFor(() => expect(container.querySelectorAll("[aria-selected=true]")).toHaveLength(1));
    expect(calls).toContainEqual(["selection.set", { object_ids: ["B"], mode: "replace" }]);
    await fireEvent.keyDown(list, { key: "End" });
    await fireEvent.keyDown(list, { key: "Enter", shiftKey: true });
    expect(calls).toContainEqual(["selection.set", { object_ids: ["C"], mode: "toggle" }]);
    await waitFor(() => expect(container.querySelectorAll("[aria-selected=true]")).toHaveLength(2));
  });
});
