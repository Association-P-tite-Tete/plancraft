// S11.4 : panneau Dossier acquéreur, piloté avec un moteur factice qui répond aux commandes du registre.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import DossierPanel from "../../../shared/ui/panels/dossier/DossierPanel.svelte";
import { generateArgs, renderPaths, lotLabel, validPath } from "../../../shared/ui/panels/dossier/dossier.js";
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

let backend;
function setup() {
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
