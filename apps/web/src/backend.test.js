// S14.2 : pont des panneaux vers le cœur WebAssembly (cœur factice).
import { describe, it, expect, vi } from "vitest";
import { webBackend } from "./backend.js";
import { fileName } from "./storage.js";

function fakeApp() {
  const calls = [];
  return {
    calls,
    call(name, args) {
      calls.push([name, JSON.parse(args)]);
      if (name === "ui_set_tool" && JSON.parse(args).name === "nope") {
        throw { code: "tool_unknown", message: "Outil inconnu" };
      }
      return JSON.stringify(name === "ui_state" ? { status: {} } : null);
    },
  };
}

describe("pont des panneaux", () => {
  it("passe les appels au cœur en JSON et redessine après un changement", async () => {
    const app = fakeApp();
    const page = { redraw: vi.fn(), file: vi.fn() };
    const b = webBackend(app, page);
    const seen = vi.fn();
    await b.listen("plancraft://refresh", seen);
    expect(await b.call("ui_state")).toEqual({ status: {} });
    expect(page.redraw).not.toHaveBeenCalled();
    await b.call("ui_set_tool", { name: "wall" });
    expect(app.calls.at(-1)).toEqual(["ui_set_tool", { name: "wall" }]);
    expect(page.redraw).toHaveBeenCalledTimes(1);
    await Promise.resolve();
    expect(seen).toHaveBeenCalledTimes(1);
  });

  it("lire les préférences ne rafraîchit pas les panneaux (S25.2, pas de boucle)", async () => {
    const app = fakeApp();
    const page = { redraw: vi.fn(), file: vi.fn() };
    const b = webBackend(app, page);
    const seen = vi.fn();
    await b.listen("plancraft://refresh", seen);
    await b.call("ui_prefs");
    await Promise.resolve();
    expect(seen).not.toHaveBeenCalled();
    expect(page.redraw).not.toHaveBeenCalled();
  });

  it("rend les erreurs du cœur comme des erreurs, avec leur code", async () => {
    const b = webBackend(fakeApp(), { redraw() {}, file() {} });
    await expect(b.call("ui_set_tool", { name: "nope" })).rejects.toMatchObject({
      message: "Outil inconnu",
      code: "tool_unknown",
    });
  });

  it("confie ouvrir et enregistrer à la page", async () => {
    const app = fakeApp();
    const page = { redraw: vi.fn(), file: vi.fn(async () => ({ path: "a.plancraft" })) };
    const b = webBackend(app, page);
    expect(await b.call("ui_action", { name: "save" })).toEqual({ path: "a.plancraft" });
    expect(page.file).toHaveBeenCalledWith("save");
    expect(app.calls).toEqual([]);
    await b.call("ui_action", { name: "undo" });
    expect(app.calls).toEqual([["ui_action", { name: "undo" }]]);
  });
});

describe("nom de fichier", () => {
  it("ajoute l'extension et retire les caractères interdits", () => {
    expect(fileName("Maison R+1")).toBe("Maison R+1.plancraft");
    expect(fileName("a/b:c")).toBe("a-b-c.plancraft");
    expect(fileName("x.plancraft")).toBe("x.plancraft");
    expect(fileName("")).toBe("PlanCraft.plancraft");
  });
});
