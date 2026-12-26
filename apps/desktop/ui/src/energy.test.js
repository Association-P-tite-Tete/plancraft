// S24.20 : panneau Énergie (REQ-09 à REQ-12) et sections thermiques de l'inspecteur (REQ-05 à
// REQ-08), avec un moteur factice qui rend les sorties des commandes.
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import Energy from "../../../shared/ui/panels/energy/Energy.svelte";
import { airRows, reportNotes, thermalRows } from "../../../shared/ui/panels/energy/energy.js";
import Inspector from "./Inspector.svelte";
import { setBackend } from "./lib/api.js";
import { appState } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const strings = {
  "energy-row-wall": "Mur",
  "opening-kind-double": "Fenêtre 2 vantaux",
  "energy-rule-unverified": "non vérifiée",
  "energy-rule-verified": "vérifiée",
  "energy-gap-wall-r": "R { $found }, minimum { $required }.",
  "energy-gap-extract-rate": "Débit trop faible.",
  "energy-section-material": "Isolation",
};
const t = translator(strings);

const report = {
  walls: [
    { wall_id: "w1", level_id: "l0", room_id: "r1", boundary: "exterior", area_mm2: 12.5e6, u_w_m2k: 0.314, thermal_data_missing: false },
    { wall_id: "w2", level_id: "l0", room_id: "r1", boundary: "unheated", area_mm2: 8e6, thermal_data_missing: true },
  ],
  windows: [{ opening_id: "o1", wall_id: "w1", kind: "double", boundary: "exterior", area_mm2: 1.62e6, uw: 1.3, thermal_data_missing: false }],
  floors: [],
  rooms: [],
  warnings: [],
};
const check = {
  zone: "H1c",
  findings: [{ rule_id: "fr.thermal.opaque_min_r", object_id: "w1", key: "wall_r", found: 2.86, required: 2.9 }],
  warnings: [{ code: "rule_unverified", message_key: "warning-rule-unverified", params: { rule_id: "fr.thermal.opaque_min_r" } }],
  data_missing: ["w2"],
  not_checked: [],
};
const air = {
  findings: [{ rule_id: "fr.ventilation.extract_rates", room_id: "k", key: "extract_rate", found: 60, required: 105 }],
  rooms: [
    { room_id: "k", required_m3h: 105, provided_m3h: 60, ok: false, rule_id: "fr.ventilation.extract_rates" },
    { room_id: "r1", provided_m3h: 0, ok: true, rule_id: "fr.ventilation.principles" },
  ],
  warnings: [],
};
const rooms = { rooms: [{ room_id: "r1", name: "Séjour" }, { room_id: "k", name: "Cuisine" }] };

function backend(over = {}) {
  const calls = [];
  const out = { "thermal.report": report, "thermal.check": check, "ventilation.check": air, "room.list": rooms, ...over };
  return {
    calls,
    names: () => calls.map(([c, a]) => (c === "ui_call" ? a.command : c)),
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      const v = out[cmd === "ui_call" ? args.command : cmd] ?? null;
      if (v?.throws) throw v.throws;
      return v;
    },
    listen: async () => () => {},
  };
}

function mount(b = backend()) {
  setBackend(b);
  const state = appState();
  state.status.project = state.status.project ?? "p";
  return { b, ...render(Energy, { state, t, run: (x) => x }) };
}

const row = (c, id) => c.querySelector(`[data-energy-row="${id}"]`);

describe("S24.20 : lignes des tableaux", () => {
  it("REQ-09 : une ligne par paroi et menuiserie, avec son écart", () => {
    const rows = thermalRows(report, check, { r1: "Séjour" });
    expect(rows.map((r) => [r.id, r.state])).toEqual([["w1", "gap"], ["w2", "missing"], ["o1", "none"]]);
    expect(rows[0].rule_id).toBe("fr.thermal.opaque_min_r");
    expect(rows[2].u).toBe(1.3);
  });
  it("REQ-10 : une ligne par pièce, avec les débits", () => {
    const rows = airRows(air, { k: "Cuisine", r1: "Séjour" });
    expect(rows.map((r) => [r.room, r.required, r.provided, r.ok])).toEqual([["Cuisine", 105, 60, false], ["Séjour", null, 0, true]]);
  });
});

describe("S24.20 : panneau Énergie", () => {
  it("le rapport dit qu'il est indicatif ; une fenêtre de toit choisit sa toiture", async () => {
    const more = {
      ...report,
      windows: [{ opening_id: "rw", roof_id: "roof1", room_id: "r1", level_id: "l0", boundary: "exterior", area_mm2: 0.9e6, uw: 1.4 }],
      warnings: [
        { code: "thermal_indicative", message_key: "warning-thermal-indicative", params: {} },
        { code: "thermal_data_missing", message_key: "warning-thermal-data-missing", params: { wall_id: "w2" } },
      ],
    };
    expect(reportNotes(more).map((w) => w.code)).toEqual(["thermal_indicative"]);
    const { container, b } = mount(backend({ "thermal.report": more }));
    await waitFor(() => expect(container.querySelector('[data-energy-note="thermal_indicative"]')).toBeTruthy());
    await waitFor(() => expect(row(container, "rw")).toBeTruthy());
    await fireEvent.click(row(container, "rw"));
    await waitFor(() => expect(b.names()).toContain("view.fit"));
    const sel = b.calls.find(([c, a]) => c === "ui_call" && a.command === "selection.set")[1].args;
    expect(sel).toEqual({ object_ids: ["roof1"] });
  });

  it("REQ-09, REQ-12 : surface, U à 2 décimales, écart, règle non vérifiée", async () => {
    const { container } = mount();
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    const w1 = row(container, "w1");
    expect(w1.querySelector("[data-energy-area]").textContent).toBe("12,50");
    expect(w1.querySelector("[data-energy-u]").textContent).toBe("0,31");
    expect(w1.textContent).toContain("R 2,86, minimum 2,90.");
    expect(w1.querySelector("[data-energy-rule]").textContent).toBe("fr.thermal.opaque_min_r");
    expect(w1.querySelector("[data-energy-badge]").dataset.energyBadge).toBe("unverified");
    expect(row(container, "w2").querySelector("[data-energy-u]").textContent).toBe("—");
  });

  it("REQ-10 : l'onglet Ventilation montre l'état de chaque pièce", async () => {
    const { container } = mount();
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    await fireEvent.click(container.querySelector('[data-energy-tab="ventilation"]'));
    await waitFor(() => expect(row(container, "k")).toBeTruthy());
    const k = row(container, "k");
    expect(k.querySelector("[data-energy-required]").textContent).toBe("105");
    expect(k.querySelector("[data-energy-provided]").textContent).toBe("60");
    expect(k.querySelector("[data-energy-state]").dataset.energyState).toBe("gap");
    expect(row(container, "r1").querySelector("[data-energy-state]").dataset.energyState).toBe("ok");
    expect(k.querySelector("[data-energy-badge]").dataset.energyBadge).toBe("verified");
  });

  it("les avertissements des contrôles sont affichés, une seule fois, même sans ligne", async () => {
    const open = { code: "thermal_room_open", message_key: "warning-thermal-room-open", params: { room_id: "r9", name: "Garage" } };
    const kitchen = { code: "ventilation_no_kitchen", message_key: "warning-ventilation-no-kitchen", params: { lot: "none", rooms: "" } };
    const { container } = mount(
      backend({
        "thermal.report": { ...report, warnings: [open] },
        "thermal.check": { ...check, warnings: [...check.warnings, open] },
        "ventilation.check": { findings: [], rooms: [], warnings: [kitchen] },
      }),
    );
    const notes = () => [...container.querySelectorAll("[data-energy-note]")].map((n) => n.dataset.energyNote);
    await waitFor(() => expect(notes()).toEqual(["thermal_room_open"]));
    await fireEvent.click(container.querySelector('[data-energy-tab="ventilation"]'));
    await waitFor(() => expect(notes()).toEqual(["ventilation_no_kitchen"]));
  });

  it("REQ-11 : un clic sélectionne et cadre l'élément", async () => {
    const { container, b } = mount();
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    await fireEvent.click(row(container, "w1"));
    await waitFor(() => expect(b.names()).toContain("view.fit"));
    const arg = (n) => b.calls.find(([c, a]) => c === "ui_call" && a.command === n)[1].args;
    expect(arg("selection.set")).toEqual({ object_ids: ["w1"] });
    expect(arg("view.fit").object_ids).toEqual(["w1"]);
  });

  it("sans code postal, le rapport reste affiché avec une mention", async () => {
    const { container } = mount(backend({ "thermal.check": { throws: { code: "climate_zone_unknown", message: "" } } }));
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    expect(container.querySelector("[data-energy-no-zone]")).toBeTruthy();
    expect(row(container, "w1").querySelector("[data-energy-state]").dataset.energyState).toBe("none");
  });

  it("sans règle pour le pays ou la date, le rapport reste affiché avec la cause", async () => {
    const message = "Aucune règle « fr.thermal.climate_zone » pour le pays FR à la date du 2006-01-01.";
    const { container } = mount(backend({ "thermal.check": { throws: { code: "rule_missing_for_country", message } } }));
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    expect(container.querySelector("[data-energy-no-zone]").textContent).toBe(message);
  });
});

describe("S24.20 : sections de l'inspecteur", () => {
  const field = (name, kind, value = null) => ({
    name, kind, value, description: name, minimum: null, maximum: null, exclusive_minimum: false, choices: [], editable: true,
  });
  it("REQ-05 à REQ-08 : chaque saisie part à la commande de sa section", async () => {
    const b = backend();
    setBackend(b);
    const id = "material.set_thermal#mineral_wool";
    const form = {
      object_id: "w1", category: "wall", command: "wall.update", id_field: "wall_id", fields: [], advanced_hint: false, phase: null,
      sections: [
        { id, command: "material.set_thermal", title: "energy-section-material", name: "Laine minérale", input: {}, fields: [field("lambda_w_mk", "number", 0.035)] },
        { id: "room.set_heated", command: "room.set_heated", title: "energy-section-room", input: {}, fields: [field("heated", "boolean", false)] },
      ],
    };
    const { container } = render(Inspector, { form, t, run: (x) => x });
    expect(container.querySelector("h3").textContent).toBe("Isolation : Laine minérale");
    const input = container.querySelector(`[data-field="${id}/lambda_w_mk"] input`);
    expect(input.value).toBe("0.035");
    await fireEvent.change(input, { target: { value: "0.032" } });
    await fireEvent.click(container.querySelector('[data-field="room.set_heated/heated"] input'));
    expect(b.calls).toEqual([
      ["ui_set_property", { field: `${id}/lambda_w_mk`, value: 0.032 }],
      ["ui_set_property", { field: "room.set_heated/heated", value: true }],
    ]);
  });
});
