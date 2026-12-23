// S24.16/REQ-05, REQ-10 : exporter et imprimer dans le navigateur (cœur factice).
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { webBackend } from "./backend.js";
import { pagePrinter, download } from "./print.js";

const DIALOG = {
  file_stem: "Maison",
  formats: [{ id: "gltf", extensions: [".glb"] }, { id: "pdf", extensions: [".pdf"] }],
};

function fakeCore(state = "done") {
  const calls = [];
  const files = new Map();
  const raw = (name, args) => {
    calls.push([name, args]);
    if (name === "ui_export_dialog") return DIALOG;
    if (name === "ui_export_start") {
      if (state === "done") files.set(args.request.path, new Uint8Array([103, 108, 84, 70]));
      return { state, path: args.request.path };
    }
    if (name === "web_print") {
      files.set(args.path, new Uint8Array([37, 80, 68, 70]));
      return { pages: 2 };
    }
    return null;
  };
  return { calls, raw, app: { file: (p) => files.get(p) } };
}

// Adresses `blob:` simulées : jsdom ne sait pas relire un Blob.
beforeEach(() => {
  vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:x");
  vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => {});
});
afterEach(() => vi.restoreAllMocks());

describe("export dans le navigateur", () => {
  it("écrit le fichier dans le cœur sous le nom du projet puis le télécharge (REQ-05)", () => {
    const core = fakeCore();
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    const p = pagePrinter(core.app, core.raw);
    const status = p.exportFile({ format: "gltf", options: {} });
    expect(status.state).toBe("done");
    expect(core.calls).toContainEqual(["ui_export_start", { request: { format: "gltf", options: {}, path: "/export/Maison.glb" } }]);
    expect(click).toHaveBeenCalledTimes(1);
    click.mockRestore();
  });

  it("ne télécharge rien quand l'export échoue (REQ-08)", () => {
    const core = fakeCore("failed");
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    expect(pagePrinter(core.app, core.raw).exportFile({ format: "gltf", options: {} }).state).toBe("failed");
    expect(click).not.toHaveBeenCalled();
    click.mockRestore();
  });

  it("nomme le fichier téléchargé", () => {
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    const created = [];
    const doc = { createElement: (tag) => { const el = document.createElement(tag); created.push(el); return el; } };
    download(new Uint8Array([1]), "Maison.dxf", doc);
    expect(created[0].download).toBe("Maison.dxf");
    click.mockRestore();
  });
});

describe("impression dans le navigateur", () => {
  it("produit le PDF des feuilles cochées et l'imprime depuis un cadre (REQ-10)", () => {
    const core = fakeCore();
    const frame = pagePrinter(core.app, core.raw).print(["S1", "S2"]);
    expect(core.calls).toContainEqual(["web_print", { path: "/print/Maison.pdf", sheetIds: ["S1", "S2"] }]);
    expect(frame.tagName).toBe("IFRAME");
    expect(document.querySelector("[data-print]")).toBe(frame);
    const print = vi.fn();
    Object.defineProperty(frame, "contentWindow", { value: { print, focus() {} } });
    frame.dispatchEvent(new Event("load"));
    expect(print).toHaveBeenCalled();
    frame.remove();
  });
});

describe("pont des panneaux : dialogue Exporter", () => {
  it("ouvre et ferme le dialogue, passe l'export et l'impression à la page", async () => {
    const app = { call: () => JSON.stringify(null) };
    const page = { redraw: vi.fn(), file: vi.fn(), dialog: vi.fn(), exportFile: vi.fn(() => ({ state: "done" })), print: vi.fn() };
    const b = webBackend(app, page);
    await b.call("ui_action", { name: "export" });
    expect(page.dialog).toHaveBeenLastCalledWith("export");
    expect(await b.call("ui_export", { request: { format: "gltf" } })).toEqual({ state: "done" });
    await b.call("ui_print", { sheetIds: ["S1"] });
    expect(page.print).toHaveBeenCalledWith(["S1"]);
    await b.call("ui_close_dialog");
    expect(page.dialog).toHaveBeenLastCalledWith(null);
  });
});
