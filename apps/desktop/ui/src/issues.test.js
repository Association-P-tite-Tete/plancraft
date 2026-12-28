// S14.17 : panneau Remarques et partage pour revue.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import IssuesPanel from "../../../shared/ui/panels/issues/IssuesPanel.svelte";
import { exportTarget } from "../../../shared/ui/export/export.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, strings } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const t = translator({ ...strings, "export-dialog-written": "{ $file } dans { $folder }", "issue-panel-missing": "Objet absent" });
const issue = (n, over = {}) => ({
  issue_id: `I${n}`, title: `Titre ${n}`, status: "Open", topic_type: "Issue", author: "Camille", created_at: "2026-12-27T10:00:00Z",
  comments: 1, viewpoints: 1, object_ids: [], missing_guids: [], text: `Texte ${n}`, level_id: "L1", ...over,
});

let backend;
let answers;
beforeEach(() => {
  answers = {
    "issue.list": () => ({ issues: [issue(1, { object_ids: ["W1"] }), issue(2, { level_id: "L0", missing_guids: ["x"], point: [10, 20] }), issue(3, { text: undefined })] }),
  };
  const base = fakeBackend(appState());
  backend = {
    ...base,
    call: async (cmd, args) => {
      base.calls.push([cmd, args]);
      return answers[cmd === "ui_call" ? args.command : cmd]?.(args) ?? null;
    },
  };
  setBackend(backend);
});
const names = () => backend.calls.map(([n, a]) => (n === "ui_call" ? a.command : n));
async function panel() {
  const state = appState();
  state.status = { ...state.status, level_id: "L1" };
  const { container } = render(IssuesPanel, { state, t, run: async (p) => p });
  await waitFor(() => expect(container.querySelectorAll("[data-issue-row]").length).toBe(3));
  return container;
}

describe("Panneau Remarques (S14.17)", () => {
  it("liste texte, auteur et date ; dit quand l'objet visé n'existe plus", async () => {
    const c = await panel();
    const row = (n) => c.querySelector(`[data-issue-row=I${n}]`);
    expect(row(1).textContent).toContain("Texte 1");
    expect(row(1).textContent).toContain("Camille");
    expect(row(1).textContent).toContain("2026");
    expect(row(3).textContent).toContain("Titre 3");
    expect(row(1).querySelector("[data-issue-missing]")).toBeNull();
    expect(row(2).querySelector("[data-issue-missing]").textContent).toBe("Objet absent");
  });

  it("dit ce que le fichier reçu n'a pas pu apporter", async () => {
    const state = appState();
    state.status = { ...state.status, issue_notes: ["2 captures n'ont pas pu être reprises."] };
    const { container } = render(IssuesPanel, { state, t, run: async (p) => p });
    expect(container.querySelector("[data-issue-note]").textContent).toContain("2 captures");
  });

  it("REQ-06 : un clic montre l'endroit, sur le niveau de la remarque", async () => {
    const c = await panel();
    await fireEvent.click(c.querySelector("[data-issue-go=I1]"));
    await waitFor(() => expect(names()).toContain("view.fit"));
    expect(names()).not.toContain("ui_set_level");
    expect(backend.calls.at(-1)[1].args).toEqual({ view_id: "plan", object_ids: ["W1"] });
    await fireEvent.click(c.querySelector("[data-issue-go=I2]"));
    await waitFor(() => expect(names().slice(-2)).toEqual(["issue.open", "view.fit"]));
    expect(names().at(-3)).toBe("ui_set_level");
    expect(backend.calls.at(-1)[1].args).toEqual({ view_id: "plan", point: [10, 20] });
    expect(c.querySelector("[data-issue-go=I2]").getAttribute("aria-pressed")).toBe("true");
  });

  it("partage : suivi jusqu'au bout, erreur affichée", async () => {
    const c = await panel();
    answers.ui_export = () => ({ state: "running", percent: 10, cancellable: true });
    answers.ui_export_status = () => ({ state: "done", path: "/tmp/Maison - revue" });
    await fireEvent.click(c.querySelector("[data-issue-share]"));
    expect(backend.calls.at(-1)).toEqual(["ui_export", { request: { format: "review", options: {} } }]);
    await waitFor(() => expect(c.querySelector("[data-issue-share-state=done] [data-written-text]")?.textContent).toBe("Maison - revue dans tmp"));
    answers.ui_export = () => ({ state: "failed", error: { message: "Dossier protégé" } });
    await fireEvent.click(c.querySelector("[data-issue-share]"));
    await waitFor(() => expect(c.querySelector("[data-issue-error]")?.textContent).toBe("Dossier protégé"));
  });

  it("le dossier porte le nom du projet et « revue »", () => {
    const dialog = { file_stem: "Maison", formats: [{ id: "review", extensions: [], folder: { entry: "index.html", suffix: "revue" } }] };
    expect(exportTarget(dialog, "review").stem).toBe("Maison - revue");
  });
});
