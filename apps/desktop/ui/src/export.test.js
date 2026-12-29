// S24.16 : fenêtres Exporter et Imprimer (REQ-01 à REQ-03, REQ-06 à REQ-14),
// même composant dans le bureau et le navigateur ; le cœur est remplacé par un exportateur
// factice qui rend ce que rendrait `ui_export_dialog`.
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import ExportDialog from "../../../shared/ui/export/ExportDialog.svelte";
import PrintDialog from "../../../shared/ui/export/PrintDialog.svelte";
import { buildRequest, convert, fileName, initialValues, ready } from "../../../shared/ui/export/export.js";
import { translator } from "./lib/i18n.js";

const t = translator({
  "export-dialog-title": "Exporter",
  "export-dialog-export": "Exporter…",
  "export-dialog-saved-in": "enregistré dans { $folder }",
  "export-dialog-cancel": "Annuler",
  "export-dialog-close": "Fermer",
  "export-dialog-default": "Par défaut",
  "export-dialog-progress": "Export en cours : { $percent } %",
  "export-dialog-written": "« { $file } » enregistré dans « { $folder } ».",
  "export-dialog-no-sheets": "Aucune feuille à imprimer.",
  "print-dialog-title": "Imprimer",
  "print-dialog-scale": "Gardez « Taille réelle (100 %) ».",
  "print-dialog-sent": "Vos feuilles sont envoyées à l'impression.",
  "print-dialog-opened": "Vos feuilles s'ouvrent dans votre lecteur de PDF.",
  "print-dialog-print": "Imprimer",
  "print-dialog-print-one": "Imprimer 1 feuille",
  "print-dialog-print-many": "Imprimer { $count } feuilles",
});

const SHEETS = [
  { sheet_id: "S1", name: "Plan RDC" },
  { sheet_id: "S2", name: "Plan R+1" },
  { sheet_id: "S3", name: "Façades" },
];

function dialog(overrides = {}) {
  return {
    formats: [
      {
        id: "pdf",
        name: "PDF (feuilles)",
        extensions: [".pdf"],
        command: "export.pdf",
        fixed: {},
        sheets: true,
        long_running: true,
        options: [
          { name: "pdfa", label: "PDF/A (archivage)", kind: "boolean", choices: [], value: null, required: false },
          { name: "image_dpi", label: "Résolution des images (ppp)", kind: "integer", choices: [], value: null, minimum: 72, maximum: 1200, required: false },
        ],
      },
      {
        id: "dxf",
        name: "DXF",
        extensions: [".dxf"],
        command: "export.dxf",
        fixed: { format: "dxf" },
        sheets: false,
        long_running: true,
        options: [
          { name: "version", label: "Version du DXF", kind: "text", choices: [], value: null, required: false, main: false },
          {
            name: "sheet_id",
            label: "Feuille (à la place du niveau)",
            kind: "choice",
            choices: SHEETS.map((s) => ({ value: s.sheet_id, label: s.name })),
            value: null,
            required: false,
            main: true,
            empty: "Aucune",
          },
        ],
      },
      { id: "dwg", name: "DWG", extensions: [".dwg"], command: "export.dxf", fixed: { format: "dwg" }, sheets: false, long_running: true, options: [] },
      { id: "ifc4", name: "IFC 4", extensions: [".ifc"], command: "export.ifc", fixed: {}, sheets: false, long_running: true, options: [] },
    ],
    groups: [
      {
        id: "pro",
        name: "Travailler avec un professionnel",
        families: [
          { id: "model", name: "Maquette du bâtiment", hint: "Pour un architecte", detail: "Tout le projet.", formats: ["ifc4"], extensions: [".ifc"] },
          { id: "plan", name: "Plan à modifier", hint: "", detail: "", formats: ["dxf", "dwg"], extensions: [".dxf", ".dwg"] },
        ],
      },
    ],
    sheets: SHEETS,
    format: null,
    file_stem: "Maison",
    can_print: true,
    ...overrides,
  };
}

/** Exportateur factice : note les appels, rend les états donnés par `statuses`. */
function fake(d = dialog(), statuses = [{ state: "done", percent: 100, path: "/tmp/Maison.pdf" }]) {
  const calls = [];
  let i = 0;
  const next = () => statuses[Math.min(i++, statuses.length - 1)];
  return {
    calls,
    dialog: async () => d,
    start: async (request) => {
      calls.push(["start", request]);
      return next();
    },
    status: async () => {
      calls.push(["status"]);
      return next();
    },
    cancel: async () => calls.push(["cancel"]),
    print: async (ids) => {
      calls.push(["print", ids]);
      return false;
    },
    openPrint: async () => calls.push(["openPrint"]),
    close: async () => calls.push(["close"]),
  };
}

const familiesOf = (c) => [...c.querySelectorAll("[data-family]")].map((b) => b.dataset.family);
const pressed = (c, selector) => c.querySelector(selector)?.getAttribute("aria-pressed");

async function open(exporter = fake(), selector = "[data-family]", component = ExportDialog) {
  const { container } = render(component, { exporter, t });
  await waitFor(() => expect(container.querySelector(selector)).not.toBeNull());
  return container;
}

describe("fenêtre Exporter", () => {
  it("range les formats rendus par le cœur par usage, sans le PDF (REQ-01, REQ-13)", async () => {
    const c = await open();
    expect(familiesOf(c)).toEqual(["model", "plan"]);
    expect(pressed(c, '[data-family="model"]')).toBe("true");
    expect(c.querySelector('[data-action="print"]')).toBeNull();
    // Un seul format : pas de choix du type de fichier.
    expect(c.querySelector("[data-format]")).toBeNull();
  });

  it("montre les réglages principaux, les autres sous « Plus de réglages » (REQ-02)", async () => {
    const c = await open();
    await fireEvent.click(c.querySelector('[data-family="plan"]'));
    expect(pressed(c, '[data-format="dxf"]')).toBe("true");
    const select = c.querySelector('[data-option="sheet_id"] select');
    expect([...select.options].map((o) => o.textContent)).toEqual(["Aucune", "Plan RDC", "Plan R+1", "Façades"]);
    expect(c.querySelector('[data-more-options] [data-option="version"]')).not.toBeNull();
    expect(c.querySelector('[data-more-options] [data-option="sheet_id"]')).toBeNull();
    // Le DXF n'a pas de cases de feuilles : la feuille est un réglage.
    expect(c.querySelector("[data-sheets]")).toBeNull();
    await fireEvent.click(c.querySelector('[data-format="dwg"]'));
    expect(pressed(c, '[data-family="plan"]')).toBe("true");
    expect(c.querySelector("[data-options]")).toBeNull();
  });

  it("dit où est le fichier, puis revient au choix (REQ-14)", async () => {
    const c = await open(fake(dialog(), [{ state: "done", percent: 100, path: "/tmp/Maison.ifc" }]));
    await fireEvent.click(c.querySelector('[data-action="export"]'));
    await waitFor(() => expect(c.querySelector("[data-written-text]")).not.toBeNull());
    const text = c.querySelector("[data-written-text]");
    expect(text.textContent.replace(/\s+/g, " ").trim()).toBe("Maison.ifc enregistré dans tmp");
    expect(text.title).toBe("/tmp/Maison.ifc");
    expect(document.activeElement).toBe(text.querySelector("h2"));
    expect(c.querySelector("[data-written-reveal]")).not.toBeNull();
    await fireEvent.click(c.querySelector('[data-action="again"]'));
    expect(familiesOf(c)).toHaveLength(2);
  });

  it("montre la progression d'un export long et l'annule (REQ-06, REQ-07)", async () => {
    const exporter = fake(dialog(), [
      { state: "running", percent: 40, message: "Écriture", cancellable: true },
      { state: "running", percent: 40, message: "Écriture", cancellable: true },
      { state: "cancelled", percent: 40, error: { code: "cancelled", message: "Annulé" } },
    ]);
    const c = await open(exporter);
    await fireEvent.click(c.querySelector('[data-action="export"]'));
    await waitFor(() => expect(c.querySelector("[data-progress]")).not.toBeNull());
    expect(c.querySelector("[data-progress] progress").value).toBe(40);
    expect(c.querySelector("[data-progress]").textContent).toContain("Export en cours : 40 %");
    await fireEvent.click(c.querySelector('[data-action="cancel-export"]'));
    expect(exporter.calls).toContainEqual(["cancel"]);
    await waitFor(() => expect(c.querySelector("[data-progress]")).toBeNull());
  });

  it("affiche l'erreur traduite et garde les réglages saisis (REQ-08)", async () => {
    const exporter = fake(dialog(), [{ state: "failed", error: { code: "io_error", message: "Écriture impossible : maison.dxf" } }]);
    const c = await open(exporter);
    await fireEvent.click(c.querySelector('[data-family="plan"]'));
    await fireEvent.change(c.querySelector('[data-option="version"] input'), { target: { value: "R2013" } });
    await fireEvent.click(c.querySelector('[data-action="export"]'));
    await waitFor(() => expect(c.querySelector("[data-export-error]").textContent).toBe("Écriture impossible : maison.dxf"));
    expect(c.querySelector('[data-option="version"] input').value).toBe("R2013");
    expect(exporter.calls[0][1].options).toEqual({ version: "R2013" });
  });

  it("présélectionne le format et les réglages retenus pour le projet (REQ-11)", async () => {
    const d = dialog({ format: "dxf" });
    d.formats[1].options[0].value = "R2013";
    const c = await open(fake(d));
    expect(pressed(c, '[data-family="plan"]')).toBe("true");
    expect(c.querySelector('[data-option="version"] input').value).toBe("R2013");
  });

  it("mène à la fenêtre Imprimer (REQ-13)", async () => {
    const exporter = fake();
    const c = await open(exporter);
    await fireEvent.click(c.querySelector('[data-action="to-print"]'));
    expect(exporter.calls).toEqual([["openPrint"]]);
  });
});

describe("page à faire relire (S14.17)", () => {
  const review = {
    id: "review",
    name: "Partager pour revue",
    extensions: [],
    command: "review.export",
    fixed: {},
    sheets: true,
    long_running: true,
    folder: { entry: "index.html", suffix: "revue", hint: "Un dossier à envoyer." },
    options: [{ name: "include_hidden", label: "Inclure ce qui est masqué à l'écran", kind: "boolean", choices: [], value: null, required: false, main: true }],
  };
  const groups = [{ id: "show", name: "Montrer", families: [{ id: "review", name: "Partager pour revue", hint: "", detail: "Une page.", formats: ["review"], extensions: [] }] }];

  it("montre la case « Inclure ce qui est masqué » et part sans feuille cochée", async () => {
    const exporter = fake(dialog({ formats: [review], groups, format: "review" }));
    const c = await open(exporter, "[data-sheet]");
    await fireEvent.click(c.querySelector('[data-option="include_hidden"] input'));
    for (const box of c.querySelectorAll("[data-sheet]")) await fireEvent.click(box);
    const go = c.querySelector('[data-action="export"]');
    expect(go.disabled).toBe(false);
    await fireEvent.click(go);
    expect(exporter.calls[0]).toEqual(["start", { format: "review", options: { include_hidden: true }, sheet_ids: [] }]);
  });

  it("prévient quand l'adresse du chantier figure sur une feuille cochée", async () => {
    const sheets = [{ sheet_id: "S1", name: "Plan", shows_address: true }, { sheet_id: "S2", name: "Coupe", shows_address: false }];
    const c = await open(fake(dialog({ formats: [review], groups, format: "review", sheets })), "[data-sheet]");
    expect(c.querySelector("[data-export-address]")).not.toBeNull();
    await fireEvent.click(c.querySelector('[data-sheet="S1"]'));
    expect(c.querySelector("[data-export-address]")).toBeNull();
  });
});

describe("fenêtre Imprimer", () => {
  const openPrint = (exporter) => open(exporter, "[data-sheet]", PrintDialog);

  it("rappelle la taille réelle et imprime les feuilles cochées (REQ-09, REQ-12)", async () => {
    const exporter = fake();
    const c = await openPrint(exporter);
    expect(c.querySelector("[data-print-scale]").textContent).toContain("Taille réelle (100 %)");
    const go = c.querySelector('[data-action="print"]');
    expect(go.textContent.trim()).toBe("Imprimer 3 feuilles");
    await fireEvent.click(c.querySelectorAll("[data-sheet]")[2]);
    expect(go.textContent.trim()).toBe("Imprimer 2 feuilles");
    await fireEvent.click(go);
    await waitFor(() => expect(exporter.calls).toContainEqual(["print", ["S1", "S2"]]));
    await waitFor(() => expect(c.querySelector("[data-export-notice]").textContent).toBe("Vos feuilles sont envoyées à l'impression."));
  });

  it("dit que le lecteur de PDF s'ouvre quand c'est lui qui imprime (REQ-09)", async () => {
    const c = await openPrint({ ...fake(), print: async () => true });
    await fireEvent.click(c.querySelector('[data-action="print"]'));
    await waitFor(() => expect(c.querySelector("[data-export-notice]").textContent).toContain("lecteur de PDF"));
  });

  it("enregistre un PDF des feuilles cochées (REQ-03, REQ-13)", async () => {
    const exporter = fake();
    const c = await openPrint(exporter);
    expect([...c.querySelectorAll("[data-sheet]")].every((b) => b.checked)).toBe(true);
    await fireEvent.click(c.querySelector('[data-print-target="pdf"]'));
    expect(c.querySelector("[data-print-scale]")).toBeNull();
    await fireEvent.click(c.querySelectorAll("[data-sheet]")[1]);
    await fireEvent.click(c.querySelector('[data-action="export"]'));
    await waitFor(() => expect(exporter.calls[0]).toEqual(["start", { format: "pdf", options: {}, sheet_ids: ["S1", "S3"] }]));
    await waitFor(() => expect(c.querySelector("[data-written-text] h2").textContent).toBe("Maison.pdf"));
  });

  it("montre l'image de chaque feuille ; sans image, le nom reste", async () => {
    const asked = [];
    const sheetImage = async (id) => {
      asked.push(id);
      if (id === "S2") throw new Error("illisible");
      return { png_base64: "AAAA" };
    };
    const c = await openPrint({ ...fake(), sheetImage });
    await waitFor(() => expect(asked).toEqual(["S1", "S2", "S3"]));
    await waitFor(() => expect(c.querySelectorAll("[data-sheet-image]")).toHaveLength(2));
    expect(c.textContent).toContain("Plan R+1");
  });

  it("coche et décoche tout ; sans feuille cochée, rien ne part", async () => {
    const c = await openPrint(fake());
    await fireEvent.click(c.querySelector("[data-check-all]"));
    expect(c.querySelector('[data-action="print"]').disabled).toBe(true);
    await fireEvent.click(c.querySelector("[data-check-all]"));
    expect(c.querySelector('[data-action="print"]').disabled).toBe(false);
  });

  it("projet sans feuille : dit quoi faire", async () => {
    const c = await open(fake(dialog({ sheets: [] })), "[data-export-hint]", PrintDialog);
    expect(c.querySelector("[data-export-hint]").textContent).toBe("Aucune feuille à imprimer.");
    expect(c.querySelector('[data-action="print"]').disabled).toBe(true);
  });
});

describe("demande d'export", () => {
  const pdf = dialog().formats[0];
  it("convertit les saisies selon la nature de l'option", () => {
    expect(convert(pdf.options[1], "300")).toBe(300);
    expect(convert(pdf.options[1], "")).toBeNull();
    expect(convert({ kind: "number" }, "1,5")).toBe(1.5);
    expect(convert(dialog().formats[1].options[1], "S2")).toBe("S2");
    expect(convert(dialog().formats[1].options[1], "inconnue")).toBeNull();
  });
  it("garde les options non vides et les feuilles du format", () => {
    expect(buildRequest(pdf, { pdfa: true, image_dpi: null }, ["S2"])).toEqual({
      format: "pdf",
      options: { pdfa: true },
      sheet_ids: ["S2"],
    });
    expect(buildRequest(dialog().formats[3], {}, ["S1"])).toEqual({ format: "ifc4", options: {} });
    expect(initialValues(pdf)).toEqual({ pdfa: null, image_dpi: null });
  });
  it("nomme le fichier d'après le projet (REQ-04) et refuse un PDF sans feuille", () => {
    expect(fileName("Maison / R+1", pdf)).toBe("Maison - R+1.pdf");
    expect(fileName("", pdf)).toBe("PlanCraft.pdf");
    const print3d = { extensions: [".stl", ".3mf"] };
    expect(fileName("Maison", print3d, { format: "3mf" })).toBe("Maison.3mf");
    expect(fileName("Maison", print3d, {})).toBe("Maison.stl");
  });

  it("option obligatoire vide : l'export attend sa valeur", () => {
    const print3d = { sheets: false, options: [{ name: "scale", required: true }, { name: "min", required: false }] };
    expect(ready(print3d, [], [], { scale: null })).toBe(false);
    expect(ready(print3d, [], [], { scale: 100 })).toBe(true);
    expect(ready(pdf, [], SHEETS)).toBe(false);
    expect(ready(pdf, ["S1"], SHEETS)).toBe(true);
  });
});
