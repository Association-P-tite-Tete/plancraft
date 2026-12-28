// S24.16 : dialogue Exporter et imprimer (REQ-01 à REQ-03, REQ-06 à REQ-08, REQ-11, REQ-12),
// même composant dans le bureau et le navigateur ; le cœur est remplacé par un exportateur
// factice qui rend ce que rendrait `ui_export_dialog`.
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import ExportDialog from "../../../shared/ui/export/ExportDialog.svelte";
import { buildRequest, convert, fileName, initialValues, ready } from "../../../shared/ui/export/export.js";
import { translator } from "./lib/i18n.js";

const t = translator({
  "export-dialog-title": "Exporter",
  "export-dialog-export": "Exporter…",
  "export-dialog-print": "Imprimer…",
  "export-dialog-cancel": "Annuler",
  "export-dialog-close": "Fermer",
  "export-dialog-default": "Par défaut",
  "export-dialog-progress": "Export en cours : { $percent } %",
  "export-dialog-written": "« { $file } » enregistré dans « { $folder } ».",
  "print-dialog-title": "Imprimer",
  "print-dialog-scale": "Imprimez en taille réelle (100 %), sans « ajuster à la page ».",
  "print-dialog-sent": "PDF confié à l'impression du système.",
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
          { name: "version", label: "Version du DXF", kind: "text", choices: [], value: null, required: false },
          {
            name: "sheet_id",
            label: "Feuille (à la place du niveau)",
            kind: "choice",
            choices: SHEETS.map((s) => ({ value: s.sheet_id, label: s.name })),
            value: null,
            required: false,
          },
        ],
      },
      { id: "ifc4", name: "IFC 4", extensions: [".ifc"], command: "export.ifc", fixed: {}, sheets: false, long_running: true, options: [] },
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
    print: async (ids) => calls.push(["print", ids]),
    close: async () => calls.push(["close"]),
  };
}

const formatsOf = (c) => [...c.querySelectorAll("[data-format]")].map((b) => b.dataset.format);

describe("dialogue Exporter", () => {
  it("liste les formats rendus par le cœur (REQ-01)", async () => {
    const { container } = render(ExportDialog, { exporter: fake(), t });
    await waitFor(() => expect(formatsOf(container)).toEqual(["pdf", "dxf", "ifc4"]));
    expect(container.querySelector('[data-format="pdf"]').getAttribute("aria-pressed")).toBe("true");
  });

  it("affiche les options du format choisi (REQ-02)", async () => {
    const { container } = render(ExportDialog, { exporter: fake(), t });
    await waitFor(() => expect(formatsOf(container)).toHaveLength(3));
    await fireEvent.click(container.querySelector('[data-format="dxf"]'));
    const options = [...container.querySelectorAll("[data-option]")].map((o) => o.dataset.option);
    expect(options).toEqual(["version", "sheet_id"]);
    const select = container.querySelector('[data-option="sheet_id"] select');
    expect([...select.options].map((o) => o.textContent)).toEqual(["Par défaut", "Plan RDC", "Plan R+1", "Façades"]);
    // Le DXF n'a pas de cases de feuilles : la feuille est une option.
    expect(container.querySelector("[data-sheets]")).toBeNull();
  });

  it("coche toutes les feuilles d'un PDF et exporte celles qui restent cochées (REQ-03)", async () => {
    const exporter = fake();
    const { container } = render(ExportDialog, { exporter, t });
    await waitFor(() => expect(container.querySelectorAll("[data-sheet]")).toHaveLength(3));
    const boxes = [...container.querySelectorAll("[data-sheet]")];
    expect(boxes.every((b) => b.checked)).toBe(true);
    await fireEvent.click(boxes[1]);
    await fireEvent.click(container.querySelector('[data-action="export"]'));
    await waitFor(() => expect(exporter.calls[0]).toEqual(["start", { format: "pdf", options: {}, sheet_ids: ["S1", "S3"] }]));
    await waitFor(() => expect(container.querySelector("[data-written-text]").textContent).toBe("« Maison.pdf » enregistré dans « tmp »."));
  });

  it("montre la progression d'un export long et l'annule (REQ-06, REQ-07)", async () => {
    const exporter = fake(dialog(), [
      { state: "running", percent: 40, message: "Écriture", cancellable: true },
      { state: "running", percent: 40, message: "Écriture", cancellable: true },
      { state: "cancelled", percent: 40, error: { code: "cancelled", message: "Annulé" } },
    ]);
    const { container } = render(ExportDialog, { exporter, t });
    await waitFor(() => expect(formatsOf(container)).toHaveLength(3));
    await fireEvent.click(container.querySelector('[data-format="ifc4"]'));
    await fireEvent.click(container.querySelector('[data-action="export"]'));
    await waitFor(() => expect(container.querySelector("[data-progress]")).not.toBeNull());
    expect(container.querySelector("[data-progress] progress").value).toBe(40);
    expect(container.querySelector("[data-progress]").textContent).toContain("Export en cours : 40 %");
    await fireEvent.click(container.querySelector('[data-action="cancel-export"]'));
    expect(exporter.calls).toContainEqual(["cancel"]);
    await waitFor(() => expect(container.querySelector("[data-progress]")).toBeNull());
  });

  it("affiche l'erreur traduite et garde les options saisies (REQ-08)", async () => {
    const exporter = fake(dialog(), [{ state: "failed", error: { code: "io_error", message: "Écriture impossible : /lecture-seule/maison.dxf" } }]);
    const { container } = render(ExportDialog, { exporter, t });
    await waitFor(() => expect(formatsOf(container)).toHaveLength(3));
    await fireEvent.click(container.querySelector('[data-format="dxf"]'));
    const version = container.querySelector('[data-option="version"] input');
    await fireEvent.change(version, { target: { value: "R2013" } });
    await fireEvent.click(container.querySelector('[data-action="export"]'));
    await waitFor(() => expect(container.querySelector("[data-export-error]").textContent).toBe("Écriture impossible : /lecture-seule/maison.dxf"));
    expect(container.querySelector('[data-option="version"] input').value).toBe("R2013");
    expect(exporter.calls[0][1].options).toEqual({ version: "R2013" });
  });

  it("présélectionne le format et les options retenus pour le projet (REQ-11)", async () => {
    const d = dialog({ format: "dxf" });
    d.formats[1].options[0].value = "R2013";
    const { container } = render(ExportDialog, { exporter: fake(d), t });
    await waitFor(() => expect(container.querySelector('[data-format="dxf"]')?.getAttribute("aria-pressed")).toBe("true"));
    expect(container.querySelector('[data-option="version"] input').value).toBe("R2013");
  });
});

describe("page à partager (S14.17)", () => {
  const review = {
    id: "review",
    name: "Page à partager",
    extensions: [],
    command: "review.export",
    fixed: {},
    sheets: true,
    long_running: true,
    folder: { entry: "index.html", suffix: "revue", hint: "Un dossier à envoyer." },
    options: [{ name: "include_hidden", label: "Inclure ce qui est masqué à l'écran", kind: "boolean", choices: [], value: null, required: false }],
  };

  it("montre la case « Inclure ce qui est masqué » et part sans feuille cochée", async () => {
    const exporter = fake(dialog({ formats: [review], format: "review" }));
    const { container } = render(ExportDialog, { exporter, t });
    await waitFor(() => expect(container.querySelectorAll("[data-sheet]")).toHaveLength(3));
    await fireEvent.click(container.querySelector('[data-option="include_hidden"] input'));
    for (const box of container.querySelectorAll("[data-sheet]")) await fireEvent.click(box);
    const go = container.querySelector('[data-action="export"]');
    expect(go.disabled).toBe(false);
    await fireEvent.click(go);
    expect(exporter.calls[0]).toEqual(["start", { format: "review", options: { include_hidden: true }, sheet_ids: [] }]);
  });

  it("un format sans option n'a pas de cadre vide", async () => {
    const { container } = render(ExportDialog, { exporter: fake(dialog({ format: "ifc4" })), t });
    await waitFor(() => expect(container.querySelector('[data-format="ifc4"]')?.getAttribute("aria-pressed")).toBe("true"));
    expect(container.querySelector("[data-options]")).toBeNull();
  });
});

describe("dialogue Imprimer", () => {
  it("rappelle la taille réelle et imprime les feuilles cochées (REQ-09, REQ-12)", async () => {
    const exporter = fake();
    const { container } = render(ExportDialog, { exporter, t, mode: "print" });
    await waitFor(() => expect(container.querySelector("[data-print-scale]")).not.toBeNull());
    expect(container.querySelector("[data-print-scale]").textContent).toContain("taille réelle (100 %)");
    // Pas de liste de formats : l'impression passe toujours par le PDF.
    expect(formatsOf(container)).toEqual([]);
    await fireEvent.click(container.querySelectorAll("[data-sheet]")[2]);
    await fireEvent.click(container.querySelector('[data-action="print"]'));
    await waitFor(() => expect(exporter.calls).toContainEqual(["print", ["S1", "S2"]]));
    expect(container.querySelector("[data-export-notice]").textContent).toBe("PDF confié à l'impression du système.");
  });

  it("sans export.pdf (navigateur sans S14.22), pas de bouton Imprimer", async () => {
    const { container } = render(ExportDialog, { exporter: fake(dialog({ can_print: false })), t });
    await waitFor(() => expect(formatsOf(container)).toHaveLength(3));
    expect(container.querySelector('[data-action="print"]')).toBeNull();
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
    expect(buildRequest(dialog().formats[2], {}, ["S1"])).toEqual({ format: "ifc4", options: {} });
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
