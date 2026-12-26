// S24.11 : panneau Feuilles, piloté avec un moteur factice qui répond aux commandes du registre.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import SheetsPanel from "../../../shared/ui/panels/sheets/SheetsPanel.svelte";
import { SCALES, paperFormat, nextName } from "../../../shared/ui/panels/sheets/sheets.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, strings } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const t = translator(strings);

function sheet(n, over = {}) {
  return {
    sheet_id: `S${n}`, number: n, name: `Plan ${n}`, format: "A3", orientation: "landscape",
    size_mm: [420, 297], margins_mm: [10, 10, 10, 10], frame_mm: [10, 10, 400, 277],
    viewports: [], revisions: [], titleblock: null, ...over,
  };
}

const SHEETS = [
  sheet(1, {
    viewports: [{ viewport_id: "V1", view_id: "RDC", view_name: "RDC", kind: "view", rect_mm: [20, 20, 200, 150], scale: "1:50", scale_override: null, clipped: true, hidden_names: ["Cuisine côté évier"], center: null, center_fixed: false, window: null }],
    titleblock: { titleblock_id: "compact", fields: [
      { name: "date", label: "Date", value: "2026-12-19", free: false },
      { name: "scale", label: "Échelle", value: "1:50", free: false },
      { name: "indice", label: "Indice", value: "A", free: true },
    ] },
    revisions: [{ index: "A", date: "2026-12-18", description: "Première diffusion" }],
  }),
  sheet(2),
  sheet(3),
];

let backend;
function setup(over = {}) {
  const s = appState({
    sheet_edit: { sheet_id: "S1", items: [], selected: { kind: "viewport", id: "V1" }, placing: null, dragging: false, schedules: [{ schedule_id: "SC1", name: "Portes" }] },
    ...over,
  });
  const base = fakeBackend(s);
  backend = {
    ...base,
    call: async (cmd, args) => {
      if (cmd === "ui_call") {
        base.calls.push([cmd, args]);
        if (args.command === "sheet.list") return { sheets: SHEETS };
        if (args.command === "view.list") return { views: [{ view_id: "RDC", name: "RDC", kind: "plan" }] };
        if (args.command === "project.get_locale") return { locale: { paper: "a3" } };
        return {};
      }
      return base.call(cmd, args);
    },
  };
  setBackend(backend);
  return s;
}
const calls = (command) => backend.calls.filter(([c, a]) => c === "ui_call" && a.command === command).map(([, a]) => a.args);
const run = async (p) => { await p; };

describe("panneau Feuilles (S24.11)", () => {
  beforeEach(() => setup());

  it("REQ-01 : les feuilles dans leur ordre, numéro, nom, format et nombre de vues", async () => {
    const { container } = render(SheetsPanel, { state: appState(), t, run });
    await waitFor(() => expect(container.querySelectorAll("[data-sheet-row]").length).toBe(3));
    const rows = [...container.querySelectorAll("[data-sheet-row]")];
    expect(rows.map((r) => r.dataset.sheetRow)).toEqual(["S1", "S2", "S3"]);
    expect(rows[0].textContent).toContain("Plan 1");
    expect(rows[0].textContent).toContain("A3");
    expect(rows[0].textContent).toContain("1 vue(s)");
  });

  it("REQ-02 : nouvelle feuille au papier du profil du projet", async () => {
    const { container } = render(SheetsPanel, { state: appState(), t, run });
    await waitFor(() => expect(container.querySelectorAll("[data-sheet-row]").length).toBe(3));
    await fireEvent.click(container.querySelector("[data-sheet-new]"));
    expect(calls("sheet.create")).toEqual([{ name: "Feuille 4", format: "A3", orientation: "landscape" }]);
    expect(paperFormat("a4")).toBe("A4");
    expect(paperFormat("letter")).toBe("A3");
    expect(nextName("Feuille", [])).toBe("Feuille 1");
  });

  it("REQ-03 : monter la feuille 3 appelle sheet.update avec son nouveau rang", async () => {
    const { container } = render(SheetsPanel, { state: appState(), t, run });
    await waitFor(() => expect(container.querySelector("[data-sheet-up=S3]")).toBeTruthy());
    expect(container.querySelector("[data-sheet-up=S1]").disabled).toBe(true);
    await fireEvent.click(container.querySelector("[data-sheet-up=S3]"));
    expect(calls("sheet.update")).toEqual([{ sheet_id: "S3", order: 2 }]);
  });

  it("REQ-04, REQ-09 : choisir une vue ou une nomenclature arme la pose au clic", async () => {
    const s = setup();
    const { container } = render(SheetsPanel, { state: s, t, run });
    await waitFor(() => expect(container.querySelector("[data-place-view=RDC]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-place-view=RDC]"));
    await fireEvent.click(container.querySelector("[data-place-schedule=SC1]"));
    const placed = backend.calls.filter(([c]) => c === "ui_sheet_place").map(([, a]) => a);
    expect(placed).toEqual([{ kind: "view", id: "RDC" }, { kind: "schedule", id: "SC1" }]);
  });

  it("REQ-05, REQ-06, REQ-08 : 8 échelles normalisées, 1:50 choisi, fenêtre qui déborde signalée", async () => {
    const s = setup();
    const { container } = render(SheetsPanel, { state: s, t, run });
    await waitFor(() => expect(container.querySelector("[data-viewport-scale]")).toBeTruthy());
    const options = [...container.querySelectorAll("[data-viewport-scale] option")].map((o) => o.textContent);
    expect(options).toEqual(["1:1", "1:5", "1:10", "1:20", "1:50", "1:100", "1:200", "1:500"]);
    expect(SCALES).toHaveLength(8);
    const select = container.querySelector("[data-viewport-scale]");
    select.value = "50";
    await fireEvent.change(select);
    expect(calls("viewport.update")).toEqual([{ viewport_id: "V1", scale: 50 }]);
    expect(container.querySelector("[data-viewport-clipped]")).toBeTruthy();
    expect(container.querySelector("[data-names-hidden]").textContent).toContain("Cuisine côté évier");
  });

  it("REQ-11, REQ-12 : un seul champ libre envoyé, champs automatiques en lecture seule", async () => {
    const s = setup();
    const { container } = render(SheetsPanel, { state: s, t, run });
    await waitFor(() => expect(container.querySelector("[data-titleblock-field=indice]")).toBeTruthy());
    expect(container.querySelector("[data-titleblock-auto=date]").readOnly).toBe(true);
    expect(container.querySelector("[data-titleblock-field=date]")).toBeNull();
    const input = container.querySelector("[data-titleblock-field=indice]");
    input.value = "B";
    await fireEvent.change(input);
    expect(calls("titleblock.set_fields")).toEqual([{ sheet_id: "S1", fields: { indice: "B" } }]);
  });

  it("REQ-13, REQ-14 : bouton Ajouter désactivé sans description ; révision ajoutée", async () => {
    const s = setup();
    const { container } = render(SheetsPanel, { state: s, t, run });
    await waitFor(() => expect(container.querySelector("[data-revision-add]")).toBeTruthy());
    const add = container.querySelector("[data-revision-add]");
    expect(add.disabled).toBe(true);
    const text = container.querySelector("[data-revision-text]");
    await fireEvent.input(text, { target: { value: "   " } });
    expect(add.disabled).toBe(true);
    await fireEvent.input(text, { target: { value: "Ajout cuisine" } });
    expect(add.disabled).toBe(false);
    await fireEvent.click(add);
    expect(calls("sheet.revision.add")).toEqual([{ sheet_ids: ["S1"], description: "Ajout cuisine" }]);
  });
});
