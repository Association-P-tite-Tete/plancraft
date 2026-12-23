// S24.19 : phase active (REQ-04, REQ-05), panneau Désordres (REQ-08 à REQ-12).
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import DefectsPanel from "../../../shared/ui/panels/defects/DefectsPanel.svelte";
import { sorted, photoType, photoPath, base64, routeDrop } from "../../../shared/ui/panels/defects/defects.js";
import { exportTarget } from "../../../shared/ui/export/export.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, phasesFixture, strings } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const t = translator({
  ...strings,
  "defect-panel-row": "N° { $number } · { $kind }",
  "defect-panel-photos": "{ $count } photo(s)",
  "defect-panel-no-room": "Hors pièce",
  "defect-severity-1": "mineure",
  "defect-severity-2": "moyenne",
  "defect-severity-3": "grave",
  "defect-photo-invalid": "Photo refusée",
});
const PNG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];
const JPEG = [0xff, 0xd8, 0xff, 0xe0, 9];

const defect = (n, severity, over = {}) => ({
  defect_id: `D${n}`, number: n, level_id: "L1", position: [0, 0], kind: "crack", kind_label: "Fissure", severity, photos: [], ...over,
});
const DEFECTS = [
  defect(1, 2, { room_name: "Séjour", photos: [{ asset_id: "a", media_type: "image/png", name: "mur.png" }] }),
  defect(2, 1),
  defect(3, 3, { room_name: "Cave", level_id: "L0", comment: "Lézarde" }),
];

let backend;
let answers;
function setup() {
  answers = {};
  const base = fakeBackend(appState());
  backend = {
    ...base,
    call: async (cmd, args) => {
      base.calls.push([cmd, args]);
      const key = cmd === "ui_call" ? args.command : cmd;
      if (answers[key]) return answers[key](args);
      if (key === "defect.list") return { defects: DEFECTS };
      if (key === "asset.add") return { asset_id: `sha-${args.args.name}` };
      return null;
    },
  };
  setBackend(backend);
}
const calls = (command) => backend.calls.filter(([c, a]) => c === "ui_call" && a.command === command).map(([, a]) => a.args);
const run = async (p) => p;
async function panel() {
  const state = appState();
  state.status = { ...state.status, level_id: "L1" };
  const { container } = render(DefectsPanel, { state, t, run });
  await waitFor(() => expect(container.querySelectorAll("[data-defect-row]").length).toBe(3));
  return container;
}
const file = (bytes, name, type) => {
  const f = new File([new Uint8Array(bytes)], name, { type });
  f.arrayBuffer ??= async () => new Uint8Array(bytes).buffer;
  return f;
};
const dropOn = (row, files) => fireEvent.drop(row, { dataTransfer: { types: ["Files"], files } });

describe("phase active (S24.19)", () => {
  const withPhase = (active, banner) => {
    const s = appState();
    s.status = { ...s.status, phases: { ...phasesFixture(), active_phase: active, banner } };
    return s;
  };

  it("REQ-04 : Existant appelle project.set_info avec active_phase", async () => {
    const b = fakeBackend(withPhase("new"));
    setBackend(b);
    const { container } = render(App, { panel: "toolbar" });
    await waitFor(() => expect(container.querySelector("[data-active-phase=new]")).toBeTruthy());
    expect(container.querySelector("[data-pick-phase=new]").getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(container.querySelector("[data-pick-phase=new]"));
    await fireEvent.click(container.querySelector("[data-pick-phase=existing]"));
    expect(b.calls.filter(([c]) => c === "ui_call")).toEqual([
      ["ui_call", { command: "project.set_info", args: { active_phase: "existing" } }],
    ]);
  });

  it("REQ-05 : bandeau de la barre d'état pendant la saisie de l'existant seulement", async () => {
    setBackend(fakeBackend(withPhase("existing", "renovation-banner-existing")));
    const { container, unmount } = render(App, { panel: "status" });
    await waitFor(() => expect(container.querySelector("[data-phase-banner]")).toBeTruthy());
    unmount();
    setBackend(fakeBackend(withPhase("new")));
    const r = render(App, { panel: "status" });
    await waitFor(() => expect(r.container.querySelector("[data-project]")).toBeTruthy());
    expect(r.container.querySelector("[data-phase-banner]")).toBeNull();
  });
});

describe("panneau Désordres (S24.19)", () => {
  beforeEach(setup);

  it("REQ-09 : gravité, pièce, nombre de photos, tri par gravité", async () => {
    const c = await panel();
    const order = () => [...c.querySelectorAll("[data-defect-row]")].map((r) => r.dataset.defectRow);
    expect(order()).toEqual(["D1", "D2", "D3"]);
    const first = c.querySelector("[data-defect-row=D1]");
    expect(first.textContent).toContain("moyenne");
    expect(first.querySelector("[data-defect-room]").textContent).toBe("Séjour");
    expect(first.querySelector("[data-defect-photos]").textContent).toBe("1 photo(s)");
    expect(c.querySelector("[data-defect-row=D2] [data-defect-room]").textContent).toBe("Hors pièce");
    const sort = c.querySelector("[data-defect-sort]");
    await fireEvent.click(sort);
    expect(order()).toEqual(["D3", "D1", "D2"]);
    await fireEvent.click(sort);
    expect(order()).toEqual(["D2", "D1", "D3"]);
    await fireEvent.click(sort);
    expect(order()).toEqual(["D1", "D2", "D3"]);
  });

  it("REQ-10 : un clic sélectionne puis cadre, sur le niveau du désordre", async () => {
    answers["selection.get"] = () => ({ object_ids: ["D2"] });
    const c = await panel();
    const pressed = () => [...c.querySelectorAll("[data-defect-go][aria-pressed=true]")].map((b) => b.dataset.defectGo);
    await waitFor(() => expect(pressed()).toEqual(["D2"]));
    await fireEvent.click(c.querySelector("[data-defect-go=D3]"));
    await waitFor(() => expect(calls("view.fit")).toEqual([{ view_id: "plan", object_ids: ["D3"] }]));
    expect(calls("selection.set")).toEqual([{ object_ids: ["D3"] }]);
    const names = backend.calls.map(([n, a]) => (n === "ui_call" ? a.command : n)).filter((n) => /set_level|selection.set|fit/.test(n));
    expect(names).toEqual(["ui_set_level", "selection.set", "view.fit"]);
  });

  it("REQ-08 : photo déposée, ajoutée comme ressource puis au désordre", async () => {
    const c = await panel();
    await dropOn(c.querySelector("[data-defect-row=D2]"), [file(JPEG, "fissure.jpg", "image/jpeg")]);
    await waitFor(() => expect(calls("defect.update")).toEqual([{ defect_id: "D2", asset_ids: ["sha-fissure.jpg"] }]));
    expect(calls("asset.add")).toEqual([{ media_type: "image/jpeg", base64: base64(new Uint8Array(JPEG)), name: "fissure.jpg" }]);
  });

  it("REQ-12 : un fichier qui n'est ni PNG ni JPEG est refusé, sans rien ajouter", async () => {
    const c = await panel();
    await dropOn(c.querySelector("[data-defect-row=D2]"), [file(PNG, "a.png", "image/png"), file([65, 66], "notes.txt", "text/plain")]);
    await waitFor(() => expect(c.querySelector("[data-defect-error]")?.textContent).toBe("Photo refusée"));
    expect(calls("asset.add")).toEqual([]);
    expect(calls("defect.update")).toEqual([]);
  });

  it("REQ-08, REQ-12 : dépôt du bureau, par le chemin des fichiers", async () => {
    const c = await panel();
    const row = c.querySelector("[data-defect-row=D1]");
    const doc = { elementFromPoint: (x, y) => (x === 10 && y === 20 ? row.firstElementChild : null) };
    expect(routeDrop(doc, { paths: ["/p/a.JPG"], x: 5, y: 5 }, 1)).toBe(false);
    expect(routeDrop(doc, { paths: ["/p/a.JPG"], x: 20, y: 40 }, 2)).toBe(true);
    await waitFor(() => expect(calls("defect.update")).toEqual([{ defect_id: "D1", add_photos: ["/p/a.JPG"] }]));
    routeDrop(doc, { paths: ["/p/notes.txt"], x: 10, y: 20 }, 1);
    await waitFor(() => expect(c.querySelector("[data-defect-error]")?.textContent).toBe("Photo refusée"));
    expect(calls("defect.update")).toHaveLength(1);
    // Contenu qui n'est pas une image : la commande refuse, le même message s'affiche.
    answers["defect.update"] = () => {
      throw Object.assign(new Error("x"), { code: "unsupported_image" });
    };
    routeDrop(doc, { paths: ["/p/faux.png"], x: 10, y: 20 }, 1);
    await waitFor(() => expect(calls("defect.update")).toHaveLength(2));
    await waitFor(() => expect(c.querySelector("[data-defect-error]")?.textContent).toBe("Photo refusée"));
  });

  it("REQ-11 : Rapport de visite lance l'export du document et suit sa progression", async () => {
    answers.ui_export = () => ({ state: "running", percent: 10, cancellable: true });
    answers.ui_export_status = () => ({ state: "done", path: "/r.pdf" });
    const c = await panel();
    await fireEvent.click(c.querySelector("[data-defect-report]"));
    expect(backend.calls).toContainEqual(["ui_export", { request: { format: "visit_report", options: {} } }]);
    await waitFor(() => expect(c.querySelector("[data-defect-report-state=running]")).toBeTruthy());
    await waitFor(() => expect(c.querySelector("[data-defect-report-state=done]")).toBeTruthy());
  });

  it("retrait d'un désordre", async () => {
    const c = await panel();
    await fireEvent.click(c.querySelector("[data-defect-delete=D2]"));
    expect(calls("defect.delete")).toEqual([{ defect_id: "D2" }]);
  });

  it("fonctions pures", () => {
    expect(sorted(null)).toEqual([]);
    expect(photoType(new Uint8Array(PNG))).toBe("image/png");
    expect(photoType(new Uint8Array([]))).toBeNull();
    expect(photoPath("C:\\p\\a.jpeg")).toBe(true);
    expect(photoPath("a.webp")).toBe(false);
    expect(atob(base64(new Uint8Array(70000).fill(65))).length).toBe(70000);
    const dialog = { file_stem: "Maison", formats: [{ id: "pdf" }], documents: [{ id: "visit_report", name: "Rapport de visite" }] };
    expect(exportTarget(dialog, "pdf").stem).toBe("Maison");
    expect(exportTarget(dialog, "visit_report").stem).toBe("Maison - Rapport de visite");
  });
});
