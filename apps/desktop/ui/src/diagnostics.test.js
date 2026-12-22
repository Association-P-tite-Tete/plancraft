// S21.1 : panneau Diagnostics, piloté avec un moteur factice qui répond aux commandes du registre.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import DiagnosticsPanel from "../../../shared/ui/panels/diagnostics/DiagnosticsPanel.svelte";
import { TYPES, statusKey, isAlert, validDate } from "../../../shared/ui/panels/diagnostics/diagnostics.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, strings } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const t = translator(strings);

const LIST = {
  today: "2026-12-07",
  diagnostics: [
    { id: "D1", type: "dpe", date: "2025-01-01", usage: "sale", valid_until: "2035-01-01", status: "valid" },
    { id: "D2", type: "electrical", date: "2023-12-20", usage: "sale", valid_until: "2026-12-20", status: "expiring_soon", days_left: 13 },
  ],
  alerts: [{ diagnostic_id: "D2", type: "electrical", status: "expiring_soon", valid_until: "2026-12-20" }],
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
        if (args.command === "diagnostic.list") return LIST;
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

describe("panneau Diagnostics (S21.1)", () => {
  beforeEach(() => setup());

  it("REQ-04, REQ-05 : statuts en pastille, fin de validité et alerte du projet", async () => {
    const { container } = render(DiagnosticsPanel, { state: appState(), t, run });
    await waitFor(() => expect(container.querySelectorAll("[data-diagnostic-row]").length).toBe(2));
    const rows = [...container.querySelectorAll("[data-diagnostic-row]")];
    expect(rows[0].textContent).toContain("DPE");
    expect(rows[0].querySelector("[data-status]").textContent).toBe("Valide");
    expect(rows[1].querySelector("[data-status]").textContent).toBe("Expire bientôt");
    expect(rows[1].textContent).toContain("valable jusqu'au 2026-12-20 (exclu)");
    expect(container.querySelector("[data-diagnostic-alerts]").textContent).toContain("1 diagnostic(s)");
  });

  it("REQ-01, REQ-02 : 9 types proposés, ajout avec date valide seulement", async () => {
    const { container } = render(DiagnosticsPanel, { state: appState(), t, run });
    await waitFor(() => expect(container.querySelector("[data-diagnostic-add]")).toBeTruthy());
    expect(container.querySelectorAll("[data-diagnostic-type] option").length).toBe(9);
    expect(TYPES).toHaveLength(9);
    const add = container.querySelector("[data-diagnostic-add]");
    expect(add.disabled).toBe(true);
    const type = container.querySelector("[data-diagnostic-type]");
    type.value = "electrical";
    await fireEvent.change(type);
    await fireEvent.input(container.querySelector("[data-diagnostic-date]"), { target: { value: "2025-01-10" } });
    await fireEvent.input(container.querySelector("[data-diagnostic-path]"), { target: { value: "/rapports/elec.pdf" } });
    expect(add.disabled).toBe(false);
    await fireEvent.click(add);
    expect(calls("diagnostic.add")).toEqual([{ type: "electrical", date: "2025-01-10", usage: "sale", file_path: "/rapports/elec.pdf" }]);
  });

  it("retrait d'un diagnostic", async () => {
    const { container } = render(DiagnosticsPanel, { state: appState(), t, run });
    await waitFor(() => expect(container.querySelector("[data-diagnostic-delete=D2]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-diagnostic-delete=D2]"));
    expect(calls("diagnostic.delete")).toEqual([{ diagnostic_id: "D2" }]);
  });

  it("fonctions pures", () => {
    expect(statusKey("expiring_soon")).toBe("diagnostic-status-expiring-soon");
    expect(statusKey("autre")).toBe("diagnostic-status-unknown");
    expect(isAlert("expired")).toBe(true);
    expect(isAlert("not_required")).toBe(false);
    expect(validDate("2026-02-29")).toBe(false);
    expect(validDate("2028-02-29")).toBe(true);
  });
});
