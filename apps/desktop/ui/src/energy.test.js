// S24.20 : panneau Énergie (REQ-09 à REQ-12) et sections thermiques de l'inspecteur (REQ-05 à
// REQ-08), avec un moteur factice qui rend les sorties des commandes.
import { describe, it, expect } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import Energy from "../../../shared/ui/panels/energy/Energy.svelte";
import { airRows, reportNotes, roomPlaces, thermalRows } from "../../../shared/ui/panels/energy/energy.js";
import Inspector from "./Inspector.svelte";
import { setBackend } from "./lib/api.js";
import { appState } from "./fixtures.js";
import { translator } from "./lib/i18n.js";

const strings = {
  "energy-row-wall": "Mur",
  "opening-kind-double": "Fenêtre 2 vantaux",
  "energy-rule-unverified": "règle non vérifiée",
  "energy-state-ok": "Conforme",
  "energy-state-review": "À examiner : { $reason }.",
  "energy-reason-solar-protection": "Sw volet fermé à saisir",
  "energy-missing-type": "Couches inconnues.",
  "energy-missing-material": "λ ou R à saisir.",
  "energy-missing-roof": "Isolant de la toiture non décrit.",
  "energy-unchecked": "Exigences non comparées. { $cause }",
  "energy-lot": "lot { $number }",
  "energy-rule-verified": "règle vérifiée",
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
  windows: [{ opening_id: "o1", room_id: "r1", wall_id: "w1", kind: "double", boundary: "exterior", area_mm2: 1.62e6, uw: 1.3, thermal_data_missing: false }],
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
  zone_rule_id: "fr.thermal.climate_zone",
  lines: [
    { object_id: "w1", room_id: "r1", state: "gap", rule_id: "fr.thermal.opaque_min_r", gaps: [{ key: "wall_r", found: 2.86, required: 2.9 }], reasons: [] },
    { object_id: "w2", room_id: "r1", state: "missing", rule_id: "fr.thermal.opaque_min_r", gaps: [], reasons: [] },
    { object_id: "o1", room_id: "r1", state: "review", rule_id: "fr.thermal.glazing", gaps: [], reasons: ["solar_protection"] },
  ],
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
    expect(rows.map((r) => [r.id, r.state])).toEqual([["w1", "gap"], ["w2", "missing"], ["o1", "review"]]);
    expect(rows[0].rule_ids).toEqual(["fr.thermal.opaque_min_r"]);
    expect(rows[1].missing).toBe("energy-missing-type");
    expect(rows[2].u).toBe(1.3);
  });
  it("un mur dehors et sur un garage : l'écart reste sur sa portion", () => {
    const wall = (boundary) => ({ wall_id: "w", level_id: "l0", room_id: "r1", boundary, area_mm2: 1e6, u_w_m2k: 0.3 });
    const line = (state, gaps = []) => ({ object_id: "w", room_id: "r1", state, rule_id: "r", gaps, reasons: [] });
    const rows = thermalRows(
      { walls: [wall("exterior"), wall("unheated")] },
      { lines: [line("gap", [{ key: "wall_r", found: 2.6, required: 3.2 }]), line("ok")] },
      {},
    );
    expect(rows.map((r) => [r.boundary, r.state, r.gaps.length])).toEqual([["exterior", "gap", 1], ["unheated", "ok", 0]]);
    // Rapports lus de part et d'autre d'une modification : aucun état plutôt qu'un état d'ailleurs.
    expect(thermalRows({ walls: [wall("exterior")] }, { lines: [{ ...line("ok"), object_id: "x" }] }, {})[0].state).toBe("none");
  });
  it("une donnée manquante dit quoi saisir, et une toiture qu'elle n'est pas calculée", () => {
    const floor = (over) => ({ level_id: "l0", room_id: "r1", area_mm2: 1e6, thermal_data_missing: true, ...over });
    const rows = thermalRows(
      { floors: [floor({ kind: "low_floor", slab_id: "s", layers: [{ material_id: "wool" }] }), floor({ kind: "roof", roof_id: "t", layers: [] })] },
      null,
      {},
    );
    expect(rows.map((r) => r.missing)).toEqual(["energy-missing-material", "energy-missing-roof"]);
  });
  it("deux cuisines se distinguent par leur niveau ou leur lot", () => {
    const list = { rooms: [{ room_id: "a", level_id: "L0", name: "Cuisine" }, { room_id: "b", level_id: "L1", name: "Cuisine" }] };
    const levels = [{ level_id: "L0", name: "RDC" }, { level_id: "L1", name: "Étage" }];
    expect(roomPlaces(list, levels)).toEqual({ a: "Cuisine · RDC", b: "Cuisine · Étage" });
    const lots = [{ number: "1", levels: [{ rooms: [{ room_id: "a" }] }] }, { number: "2", levels: [{ rooms: [{ room_id: "b" }] }] }];
    expect(roomPlaces({ rooms: list.rooms.map((r) => ({ ...r, level_id: "L0" })) }, levels, lots, (n) => `lot ${n}`)).toEqual({ a: "Cuisine · lot 1", b: "Cuisine · lot 2" });
  });
  it("#696 : un mur mitoyen dit qu'il n'est pas contrôlé, un faux plafond isolé garde sa ligne", () => {
    const more = {
      walls: [{ wall_id: "w", level_id: "l0", room_id: "r1", boundary: "heated_building", area_mm2: 1e6, thermal_data_missing: false }],
      floors: [{ kind: "upper_floor", ceiling_id: "c1", level_id: "l0", room_id: "r1", boundary: "unheated", area_mm2: 1e6, u_w_m2k: 0.2, thermal_data_missing: false }],
      windows: [],
    };
    const lines = [{ object_id: "w", room_id: "r1", state: "no_rule", gaps: [], reasons: [] }, { object_id: "c1", room_id: "r1", state: "ok", gaps: [], reasons: [] }];
    const rows = thermalRows(more, { lines }, { r1: "Séjour" });
    expect(rows.map((r) => [r.id, r.boundary, r.state, r.missing])).toEqual([["w", "heated_building", "no_rule", null], ["c1", "unheated", "ok", null]]);
    // Le faux plafond ne se choisit pas dans la vue : la ligne vise sa pièce.
    expect(rows.map((r) => r.pick)).toEqual(["w", "r1"]);
  });
  it("REQ-10 : une ligne par pièce, avec les débits", () => {
    const rows = airRows(air, { k: "Cuisine", r1: "Séjour" });
    expect(rows.map((r) => [r.room, r.required, r.provided, r.ok])).toEqual([["Cuisine", 105, 60, false], ["Séjour", null, 0, true]]);
  });
});

describe("S24.20 : panneau Énergie", () => {
  it("le rapport dit qu'il est indicatif ; une fenêtre de toit se choisit elle-même", async () => {
    const more = {
      ...report,
      windows: [{ opening_id: "rw", roof_id: "roof1", room_id: "r1", level_id: "l0", boundary: "exterior", area_mm2: 0.9e6, uw: 1.4 }],
      warnings: [
        { code: "thermal_indicative", message_key: "warning-thermal-indicative", params: {} },
        { code: "thermal_data_missing", message_key: "warning-thermal-data-missing", params: { wall_id: "w2" } },
      ],
    };
    expect(reportNotes(new Set(), more).map((w) => w.code)).toEqual(["thermal_indicative"]);
    const { container, b } = mount(backend({ "thermal.report": more }));
    await waitFor(() => expect(container.querySelector('[data-energy-note="thermal_indicative"]')).toBeTruthy());
    await waitFor(() => expect(row(container, "rw")).toBeTruthy());
    await fireEvent.click(row(container, "rw"));
    await waitFor(() => expect(b.names()).toContain("view.fit"));
    const sel = b.calls.find(([c, a]) => c === "ui_call" && a.command === "selection.set")[1].args;
    expect(sel).toEqual({ object_ids: ["rw"] });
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
    // REQ-12 : chaque ligne dit son état et sa règle, motif d'examen compris.
    expect(row(container, "w2").textContent).toContain("Couches inconnues.");
    expect(row(container, "o1").textContent).toContain("À examiner : Sw volet fermé à saisir.");
    expect(row(container, "o1").querySelector("[data-energy-rule]").textContent).toBe("fr.thermal.glazing");
    expect(row(container, "o1").querySelector("[data-energy-badge]").dataset.energyBadge).toBe("verified");
  });

  it("REQ-12 : la règle de la zone a son badge, et toute règle non vérifiée se lit quelque part", async () => {
    const doubt = (rule_id) => ({ code: "rule_unverified", message_key: "warning-rule-unverified", params: { rule_id } });
    const { container } = mount(
      backend({
        "thermal.check": { ...check, warnings: ["fr.thermal.climate_zone", "fr.thermal.opaque_min_r", "fr.autre"].map(doubt) },
      }),
    );
    await waitFor(() => expect(container.querySelector(".zone [data-energy-rule]")?.textContent).toBe("fr.thermal.climate_zone"));
    expect(container.querySelector(".zone [data-energy-badge]").dataset.energyBadge).toBe("unverified");
    // Seule la règle absente des lignes demande une note.
    expect(container.querySelectorAll('[data-energy-note="rule_unverified"]')).toHaveLength(1);
  });

  it("les onglets se parcourent aux flèches ; sans règle du pays, aucun usage n'est demandé", async () => {
    const missing = { code: "rule_missing_for_country", message_key: "m", params: {} };
    const { container } = mount(backend({ "ventilation.check": { findings: [], rooms: [], warnings: [missing] } }));
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    await fireEvent.keyDown(container.querySelector('[data-energy-tab="thermal"]'), { key: "ArrowRight" });
    expect(container.querySelector('[data-energy-tab="ventilation"]').getAttribute("aria-selected")).toBe("true");
    await waitFor(() => expect(container.querySelector('[data-energy-note="rule_missing_for_country"]')).toBeTruthy());
    expect(container.querySelector("[data-energy-empty]")).toBeNull();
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
    const { container } = mount(backend({ "thermal.check": { throws: { code: "climate_zone_unknown", message: "Zone climatique inconnue." } } }));
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    expect(container.querySelector("[data-energy-no-zone]")).toBeTruthy();
    expect(row(container, "w1").querySelector("[data-energy-state]").dataset.energyState).toBe("none");
  });

  it("sans règle pour le pays ou la date, le rapport reste affiché avec la cause", async () => {
    const message = "Aucune règle « fr.thermal.climate_zone » pour le pays FR à la date du 2006-01-01.";
    const { container } = mount(backend({ "thermal.check": { throws: { code: "rule_missing_for_country", message } } }));
    await waitFor(() => expect(row(container, "w1")).toBeTruthy());
    expect(container.querySelector("[data-energy-no-zone]").textContent).toBe(`Exigences non comparées. ${message}`);
  });
});

describe("S24.20 : nombres saisis en anglais", () => {
  const field = (name, over) => ({
    name, kind: "number", value: 900, description: name, minimum: null, maximum: null, exclusive_minimum: false, choices: [], editable: true, ...over,
  });
  it("une virgule et trois chiffres séparent les milliers ; un petit réglage refuse de deviner", async () => {
    const b = backend();
    setBackend(b);
    const refused = [];
    const form = {
      object_id: "o", category: "opening", command: "door.update", id_field: "opening_id", advanced_hint: false, phase: null, sections: [],
      fields: [field("width"), field("uw", { value: 1.3, maximum: 20 })],
    };
    const run = (p) => p.catch((e) => refused.push(e.message));
    const { container } = render(Inspector, { form, lang: "en", t, run });
    const type = async (name, value) => {
      const el = container.querySelector(`[data-field="${name}"] input`);
      await fireEvent.change(el, { target: { value } });
      return el.value;
    };
    for (const v of ["1,200", "1,200.5", "0,035", "1,25", "Infinity"]) await type("width", v);
    expect(await type("uw", "1,200")).toBe("1.3");
    await type("uw", "1,3");
    const sent = b.calls.filter(([c]) => c === "ui_set_property").map(([, a]) => [a.field, a.value]);
    expect(sent).toEqual([["width", 1200], ["width", 1200.5], ["width", 0.035], ["width", 1.25], ["uw", 1.3]]);
    expect(refused).toEqual(["inspector-number-unclear"]);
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
    const { container } = render(Inspector, { form, lang: "fr", t, run: (x) => x });
    expect(container.querySelector("h3").textContent).toBe("Isolation : Laine minérale");
    const input = container.querySelector(`[data-field="${id}/lambda_w_mk"] input`);
    expect(input.value).toBe("0,035");
    // « 1,3 » dans un navigateur en anglais deviendrait 13 dans un champ `type="number"`.
    expect([input.type, input.inputMode]).toEqual(["text", "decimal"]);
    await fireEvent.change(input, { target: { value: "abc" } });
    expect(input.value).toBe("0,035");
    await fireEvent.change(input, { target: { value: "0,032" } });
    await fireEvent.click(container.querySelector('[data-field="room.set_heated/heated"] input'));
    expect(b.calls).toEqual([
      ["ui_set_property", { field: `${id}/lambda_w_mk`, value: 0.032 }],
      ["ui_set_property", { field: "room.set_heated/heated", value: true }],
    ]);
  });
});
