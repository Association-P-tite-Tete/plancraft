// S11.4, S11.10 : panneau Dossiers, piloté avec un moteur factice qui répond aux commandes du registre.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import DossierPanel from "../../../shared/ui/panels/dossier/DossierPanel.svelte";
import {
  defaults,
  fileStem,
  generateArgs,
  imageChoice,
  imageMode,
  lotLabel,
  renderPaths,
  restore,
  validPath,
  visitArgs,
} from "../../../shared/ui/panels/dossier/dossier.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, strings } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const t = translator(strings);

const LOTS = {
  lots: [
    { lot_id: "L1", number: "1", name: "T2 rez-de-chaussée" },
    { lot_id: "L2", number: "2" },
  ],
  unassigned_rooms: [],
};
const RESULT = {
  path: "/out/dossier.pdf",
  pages: 9,
  missing_sections: ["diagnostics"],
  warnings: [{ code: "rule_unverified", rule_id: "fr.surface.carrez" }],
};

/** Pages rendues par le moteur factice. */
const page = (n) => ({
  page: n,
  pages: 3,
  title: n === 1 ? "Couverture" : "Le séjour",
  image: "iVBORw0KGgo=",
  slots: [
    { key: "cover", title: "Couverture", page: 1 },
    { key: "room:r1", title: "Le séjour", page: 2 },
  ],
  texts: [
    { key: "cover", title: "Couverture", text: "Maison avec jardin", page: 1 },
    { key: "room:r1", title: "Le séjour", text: "La pièce à vivre.", page: 2 },
  ],
  missing_sections: ["site"],
  warnings: [],
});

let backend;
let memory;
/** Tâches : `hold` garde la tâche en cours jusqu'à l'annulation. */
let hold;
function setup() {
  memory = null;
  hold = false;
  let task = null;
  const s = appState();
  const base = fakeBackend(s);
  backend = {
    ...base,
    call: async (cmd, args) => {
      if (cmd === "ui_call") {
        base.calls.push([cmd, args]);
        if (args.command === "lot.report") return LOTS;
        if (args.command === "dossier.generate") return RESULT;
        return {};
      }
      if (cmd.startsWith("ui_task") || cmd.startsWith("ui_pick") || cmd.includes("panel_memory")) base.calls.push([cmd, args]);
      if (cmd === "ui_task_start") {
        const output =
          args.command === "dossier.preview"
            ? page(args.args.page)
            : { path: args.args.path, pages: 3, missing_sections: ["site"], warnings: [] };
        task = { state: hold ? "running" : "done", percent: 40, output };
        return task;
      }
      if (cmd === "ui_task_status") return task;
      if (cmd === "ui_task_cancel") {
        task = { state: "cancelled", percent: 40, output: null };
        return null;
      }
      if (cmd === "ui_pick_file") return args.save ? `/out/${args.save}` : "/photos/sejour.jpg";
      if (cmd === "ui_panel_memory") return memory;
      if (cmd === "ui_set_panel_memory") {
        memory = args.value;
        return null;
      }
      return base.call(cmd, args);
    },
  };
  setBackend(backend);
  return s;
}
const calls = (command) => backend.calls.filter(([c, a]) => c === "ui_call" && a.command === command).map(([, a]) => a.args);

describe("panneau Dossier acquéreur (S11.4)", () => {
  beforeEach(() => setup());

  it("génère le dossier pour les lots et visuels choisis, puis montre le résultat", async () => {
    const { container } = render(DossierPanel, { state: appState(), t });
    await fireEvent.change(container.querySelector("[data-dossier-model]"), { target: { value: "standard" } });
    await waitFor(() => expect(container.querySelectorAll("[data-dossier-lot]").length).toBe(2));
    const go = container.querySelector("[data-dossier-generate]");
    expect(go.disabled).toBe(true);
    await fireEvent.input(container.querySelector("[data-dossier-path]"), { target: { value: "/out/dossier.pdf" } });
    expect(go.disabled).toBe(false);
    await fireEvent.input(container.querySelector("[data-dossier-renders]"), { target: { value: "/r/salon.png\n\n/r/facade.jpg" } });
    await fireEvent.click(container.querySelector("[data-dossier-lot=L2]"));
    await fireEvent.click(go);
    expect(calls("dossier.generate")).toEqual([
      { path: "/out/dossier.pdf", renders: ["/r/salon.png", "/r/facade.jpg"], lot_ids: ["L1"] },
    ]);
    await waitFor(() => expect(container.querySelector("[data-dossier-result]")).toBeTruthy());
    expect(container.querySelector("[data-dossier-result]").textContent).toContain("9 pages");
    expect(container.querySelector("[data-dossier-missing]").textContent).toContain("Diagnostics");
    expect(container.querySelector("[data-dossier-warning=rule_unverified]").textContent).toContain("fr.surface.carrez");
  });

  const tasks = () => backend.calls.filter(([c]) => c === "ui_task_start").map(([, a]) => a);

  it("S11.10/REQ-19 : aperçu page par page, image, texte, énergie, puis PDF", async () => {
    const { container } = render(DossierPanel, { state: appState(), t });
    const $ = (s) => container.querySelector(s);
    await waitFor(() => expect($("[data-dossier-length=short]")).toBeTruthy());
    await fireEvent.click($("[data-dossier-length=short]"));
    await fireEvent.change($("[data-dossier-energy]"), { target: { value: "C" } });
    await fireEvent.click($("[data-dossier-preview]"));
    await waitFor(() => expect($("[data-dossier-stage] img")).toBeTruthy());
    expect(tasks()[0]).toEqual({
      command: "dossier.preview",
      args: { template_id: "visit", length: "short", energy_target: "C", page: 1 },
    });
    expect($("[data-dossier-text=cover]").value).toBe("Maison avec jardin");
    expect($("[data-dossier-image='room:r1']")).toBeNull();
    expect($("[data-dossier-section=site]").closest("label").className).toContain("missing");

    await fireEvent.click($("[data-dossier-next]"));
    await waitFor(() => expect($("[data-dossier-image='room:r1']")).toBeTruthy());
    expect($("[data-dossier-stale]")).toBeNull();
    await fireEvent.change($("[data-dossier-image='room:r1']"), { target: { value: "file" } });
    await fireEvent.change($("[data-dossier-text='room:r1']"), { target: { value: "Une pièce claire." } });
    await waitFor(() => expect($("[data-dossier-stale]")).toBeTruthy());

    await fireEvent.click($("[data-dossier-write]"));
    await waitFor(() => expect($("[data-dossier-result]")).toBeTruthy());
    const last = tasks().at(-1);
    expect(last.command).toBe("dossier.generate");
    expect(last.args).toMatchObject({
      images: { "room:r1": { path: "/photos/sejour.jpg" } },
      texts: { "room:r1": "Une pièce claire." },
      energy_target: "C",
    });
    expect(last.args.path).toMatch(/brochure\.pdf$/);
    // Les choix sont gardés pour ce projet.
    expect(memory).toMatchObject({ length: "short", energy: "C" });
  });

  it("S11.10 : un calcul long s'annule", async () => {
    hold = true;
    const { container } = render(DossierPanel, { state: appState(), t });
    await waitFor(() => expect(container.querySelector("[data-dossier-preview]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-dossier-preview]"));
    await waitFor(() => expect(container.querySelector("[data-dossier-cancel]")).toBeTruthy());
    expect(container.querySelector("[data-dossier-write]").disabled).toBe(true);
    await fireEvent.click(container.querySelector("[data-dossier-cancel]"));
    await waitFor(() => expect(container.querySelector("[data-dossier-progress]")).toBeNull());
    expect(container.querySelector("[data-dossier-stage] img")).toBeNull();
  });

  it("S11.10 : dans le navigateur, la brochure renvoie à l'application de bureau", async () => {
    const call = backend.call;
    backend.call = async (cmd, args) => {
      if (cmd === "ui_panel_memory") throw new Error("commande inconnue");
      return call(cmd, args);
    };
    const { container } = render(DossierPanel, { state: appState(), t });
    await waitFor(() => expect(container.querySelector("[data-dossier-desktop-only]")).toBeTruthy());
    expect(container.querySelector("[data-dossier-write]")).toBeNull();
  });

  it("S11.10 : entrée de la commande, seulement ce qui est choisi", () => {
    const v = defaults();
    expect(visitArgs(v)).toEqual({ template_id: "visit", length: "full" });
    v.hidden = ["site", "contact"];
    v.contact.phone = " 01 23 45 67 89 ";
    v.address = true;
    const a = visitArgs(v);
    expect(a.sections).toEqual(["cover", "welcome", "outside", "rooms", "plans", "open_house", "notice", "energy"]);
    expect(a.contact).toEqual({ phone: "01 23 45 67 89" });
    expect(a.show_address).toBe(true);
    expect(restore(null)).toEqual(defaults());
    expect(restore({ energy: "B", contact: { name: "Agence" } })).toMatchObject({
      energy: "B",
      length: "full",
      contact: { name: "Agence", phone: "" },
    });
    expect([imageMode(undefined), imageMode({ view_id: "3d" }), imageMode({ path: "a.png" })]).toEqual(["auto", "view", "file"]);
    expect(imageChoice("view")).toEqual({ view_id: "3d" });
    expect(imageChoice("auto")).toBeNull();
    expect(fileStem("Maison: A/B")).toBe("Maison- A-B - brochure");
    expect(fileStem(null)).toBe("brochure");
  });

  it("fonctions pures", () => {
    expect(renderPaths(" a.png \n\n b.jpg ")).toEqual(["a.png", "b.jpg"]);
    expect(lotLabel({ number: "3" })).toBe("3");
    expect(lotLabel({ number: "3", name: "Studio" })).toBe("3 Studio");
    expect(validPath("x.PDF")).toBe(true);
    expect(validPath("x.png")).toBe(false);
    const lots = [{ lot_id: "A" }, { lot_id: "B" }];
    expect(generateArgs(" o.pdf ", lots, new Set(["A", "B"]), "")).toEqual({ path: "o.pdf" });
    expect(generateArgs("o.pdf", [], new Set(), "r.png")).toEqual({ path: "o.pdf", renders: ["r.png"] });
  });
});
