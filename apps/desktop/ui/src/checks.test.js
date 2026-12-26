// S24.13 : panneau Conformité. Résultats de `checks.run`, explication par `rules.explain`,
// appels par `ui_call` (S24.2).
import { describe, it, expect, vi } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import ChecksPanel from "./panels/ChecksPanel.svelte";
import { setBackend } from "./lib/api.js";
import { translator } from "./lib/i18n.js";
import { appState, strings } from "./fixtures.js";
import { bySeverity, throttle, measure, message } from "../../../shared/ui/checks/checks.js";

const texts = {
  ...strings,
  "panel-checks-severity-error": "Erreurs",
  "panel-checks-severity-warning": "Avertissements",
  "panel-checks-severity-advice": "Conseils",
  "checks-rule-unverified": "Règle non vérifiée",
  "checks-stair-riser-too-high": "Hauteur de marche de { $value } mm, au-dessus de { $limit } mm.",
  "checks-plumb-counter-slope": "Contre-pente de { $value } %",
  "checks-no-regulatory-check": "Aucune règle pour la juridiction { $jurisdiction }",
  "warning-rule-unverified": "Règle { $rule_id } non vérifiée",
  "warning-height-assumed": "Hauteur du niveau",
  "warning-profile-not-rental": "Profil autre que location",
  "panel-decency-lot": "Lot { $number }",
  "panel-decency-min": "min. { $value }",
  "panel-decency-no-rule": "Aucune règle de décence",
  "checks-elec-rule-unverified": "Électricité : règles non relues",
  "checks-elec-edition-to-determine": "Électricité : édition supposée ({ $edition })",
  "checks-nothing-evaluated": "Aucune règle du pays n'a pu être comparée",
  "finding-below-min": "{ $property } vaut { $value }, sous le minimum de { $limit }.",
  "finding-property-riser-height": "Hauteur de marche",
  "panel-checks-rules-evaluated": "Règles comparées : { $count }",
  "panel-checks-advice-evaluated": "Conseils comparés : { $count }",
  "panel-checks-rules-profiles": "profil : { $profiles }",
  "profile-new_sale": "Neuf vendu",
  "checks-new-rental-not-checked": "Escalier d'une maison neuve louée : non contrôlé",
  "panel-checks-rules-by": "contrôle : { $source }",
  "panel-checks-version": "version { $version }",
  "panel-checks-verified-on": "vérifiée le { $date }",
};
const t = translator(texts);

const f = (severity, extra = {}) => ({
  source: "stair.check", severity, message_key: "checks-stair-riser-too-high", params: { value: 190, limit: 180 },
  object_ids: ["S1"], level_id: "L0", rule_id: "fr.stairs.riser", rule_status: "verified", value: 190, limit: 180, unit: "mm", ...extra,
});

function report(over = {}) {
  return {
    findings: [
      f("error"),
      f("error", { source: "plumb.check", message_key: "checks-plumb-counter-slope", params: { value: -1 }, object_ids: ["P1"], level_id: "L1", rule_id: undefined, rule_status: undefined }),
      f("warning", { rule_status: "unverified", rule_id: "fr.stairs.headroom" }),
      f("warning"),
      f("warning"),
    ],
    failed_checks: [],
    ran: ["kitchen.check", "plumb.check", "rules.check", "stair.check"],
    warnings: [],
    ...over,
  };
}

const criteria = (area, height, volume) => [
  { key: "area", unit: "m2", measured: area, threshold: 9, ok: area >= 9 },
  { key: "ceiling_height", unit: "mm", measured: height, threshold: 2200, ok: height >= 2200 },
  { key: "volume", unit: "m3", measured: volume, threshold: 20, ok: volume >= 20 },
];
const decency = {
  rule_ids: ["fr.decence.main_room"], sources: [], thresholds: { min_area: 9, min_ceiling_height: 2200, min_volume: 20 },
  dwellings: [
    { lot_id: "LOT1", number: "1", ok: true, main_room_id: "R1", rooms: [{ room_id: "R1", name: "Séjour", ok: true, criteria: criteria(9.6, 2500, 24) }] },
    { lot_id: "LOT2", number: "2", ok: false, rooms: [{ room_id: "R2", name: "Studio", ok: false, criteria: criteria(7, 2400, 16.8) }] },
  ],
  warnings: [{ code: "rule_unverified", rule_id: "fr.decence.main_room" }, { code: "profile_not_rental" },
    { code: "height_assumed", room_id: "R1", name: "Séjour" }, { code: "height_assumed", room_id: "R2", name: "Studio" }],
};

function backend(out = report(), dec = decency) {
  const calls = [];
  return {
    calls,
    setLevel: [],
    commands: () => calls.filter(([c]) => c === "ui_call").map(([, a]) => [a.command, a.args]),
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "ui_set_level") return null;
      if (cmd !== "ui_call") return null;
      switch (args.command) {
        case "checks.run":
          return out;
        case "project.regulatory.get":
          return { profile: "renovation", reference_date: "2026-12-23" };
        case "decency.check":
          return dec;
        case "selection.set":
          return { object_ids: args.args.object_ids, selection: [{ id: args.args.object_ids[0], category: "pipe", level_id: "L1" }] };
        case "rules.explain":
          return {
            id: args.args.id, summary: "La hauteur de marche ne dépasse pas la limite.", status: "unverified",
            source: { text: "Règles de l'art", article: "§ 2", version: "2026-01-01" }, verified_on: "2026-12-11",
          };
        default:
          return {};
      }
    },
  };
}

function mount(b, over = {}) {
  setBackend(b);
  const run = async (p) => {
    try {
      await p;
    } catch {
      /* affiché par la coquille */
    }
  };
  return render(ChecksPanel, { state: appState(over), t, run });
}

describe("panneau Conformité", () => {
  it("groupe par gravité avec le compte (REQ-08)", async () => {
    const { container } = mount(backend());
    await waitFor(() => expect(container.querySelectorAll("[data-checks-group]")).toHaveLength(2));
    const groups = [...container.querySelectorAll("[data-checks-group]")].map((g) => [g.dataset.checksGroup, g.querySelector("[data-checks-count]").textContent]);
    expect(groups).toEqual([["error", "(2)"], ["warning", "(3)"]]);
    expect(container.querySelector("[data-checks-group=error] h3").textContent).toContain("Erreurs");
    expect(container.textContent).toContain("Hauteur de marche de 190 mm, au-dessus de 180 mm.");
  });

  it("clic : sélection, niveau des objets, cadrage (REQ-09)", async () => {
    const b = backend();
    const { container } = mount(b, { status: { ...appState().status, level_id: "L0" } });
    await waitFor(() => expect(container.querySelectorAll("[data-finding-pick]")).toHaveLength(5));
    await fireEvent.click(container.querySelector("[data-finding=\"plumb.check\"] [data-finding-pick]"));
    await waitFor(() => expect(b.commands()).toContainEqual(["view.fit", { view_id: "plan", object_ids: ["P1"] }]));
    expect(b.commands()).toContainEqual(["selection.set", { object_ids: ["P1"] }]);
    expect(b.calls).toContainEqual(["ui_set_level", { levelId: "L1" }]);
    const order = b.calls.map(([c, a]) => (c === "ui_call" ? a.command : c));
    expect(order.indexOf("ui_set_level")).toBeLessThan(order.indexOf("view.fit"));
  });

  it("dépli : explication de la règle, source, version, date (REQ-10)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelectorAll("[data-finding-explain]").length).toBeGreaterThan(0));
    await fireEvent.click(container.querySelector("[data-finding-explain]"));
    await waitFor(() => expect(container.querySelector("[data-rule-explain]")).toBeTruthy());
    const text = container.querySelector("[data-rule-explain]").textContent;
    expect(text).toContain("La hauteur de marche ne dépasse pas la limite.");
    expect(text).toContain("Règles de l'art");
    expect(text).toContain("version 2026-01-01");
    expect(text).toContain("vérifiée le 2026-12-11");
    expect(b.commands()).toContainEqual(["rules.explain", { id: "fr.stairs.riser", language: "fr" }]);
  });

  it("mention « Règle non vérifiée » (REQ-11)", async () => {
    const { container } = mount(backend());
    await waitFor(() => expect(container.querySelectorAll("[data-rule-unverified]")).toHaveLength(1));
    expect(container.querySelector("[data-rule-unverified]").textContent).toContain("Règle non vérifiée");
    expect(container.querySelector("[data-rule-unverified]").tagName).toBe("EM");
  });

  it("au plus un checks.run par seconde (REQ-12)", () => {
    let clock = 0;
    const timers = [];
    const fn = vi.fn();
    const request = throttle(fn, 1000, () => clock, (cb, d) => timers.push([cb, clock + d]));
    for (let i = 0; i < 10; i++) {
      clock = i * 100;
      request();
    }
    expect(fn).toHaveBeenCalledTimes(1);
    expect(timers).toHaveLength(1);
    clock = timers[0][1];
    timers[0][0]();
    expect(fn).toHaveBeenCalledTimes(2);
  });

  it("projet sans règles : avertissement en tête (REQ-13)", async () => {
    const { container } = mount(backend(report({ findings: [], warnings: [{ code: "no_regulatory_check", jurisdiction: "ZZ" }] })));
    await waitFor(() => expect(container.querySelector("[data-checks-warning=no_regulatory_check]")).toBeTruthy());
    const first = container.querySelector(".checks-panel").firstElementChild;
    expect(first.dataset.checksWarning).toBe("no_regulatory_check");
    expect(first.textContent).toContain("ZZ");
    // Jamais « aucun point à corriger » à côté de « aucun contrôle » (#570).
    expect(container.querySelector("[data-checks-empty]")).toBeNull();
  });

  it("réserves reprises d'un contrôle, même sans écart (S08.4/REQ-08)", async () => {
    const warnings = [{ code: "rule_unverified", source: "elec.check", rule_ids: ["fr.electrical.rooms"], edition: "série 2024" },
      { code: "edition_to_determine", source: "elec.check", rule_ids: ["fr.electrical.rooms"], edition: "série 2024" }];
    const { container } = mount(backend(report({ findings: [], warnings })));
    await waitFor(() => expect(container.querySelector("[data-checks-warning=rule_unverified]")).toBeTruthy());
    expect(container.querySelector("[data-checks-warning=rule_unverified]").textContent).toBe("Électricité : règles non relues");
    expect(container.querySelector("[data-checks-warning=edition_to_determine]").textContent).toContain("série 2024");
  });

  it("règles comparées et non évaluées, rien d'évalué annoncé (#570)", async () => {
    const rules = {
      evaluated: [{ rule_id: "fr.a.b", status: "verified", objects: 2 }, { rule_id: "fr.a.c", status: "verified", objects: 0 }],
      not_evaluated: [{ rule_id: "fr.stairs.blondel", status: "verified", checked_by: "stair.check" }, { rule_id: "fr.electrical.rooms", status: "unverified" }],
    };
    const b = backend(report({ findings: [], rules, warnings: [{ code: "nothing_evaluated" }] }));
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelector("[data-checks-rules]")).toBeTruthy());
    expect(container.querySelector("[data-checks-warning=nothing_evaluated]").textContent).toContain("Aucune règle du pays");
    expect(container.querySelector("[data-checks-empty]")).toBeNull();
    expect(container.querySelector("[data-rules-evaluated]").textContent).toBe("Règles comparées : 1");
    const items = [...container.querySelectorAll("[data-rules-list=not-evaluated] li")].map((l) => l.textContent.replace(/\s+/g, " ").trim());
    expect(items[0]).toContain("contrôle : stair.check");
    expect(items[1]).toContain("Règle non vérifiée");
    await fireEvent.click(container.querySelector('[data-rule-explain-toggle="fr.electrical.rooms"]'));
    await waitFor(() => expect(b.commands()).toContainEqual(["rules.explain", { id: "fr.electrical.rooms", language: "fr" }]));
    await waitFor(() => expect(container.querySelector("[data-rules-list=not-evaluated]").textContent).toContain("ne dépasse pas la limite"));
  });

  it("règles sans objet et hors profil nommées, conseils sans pays à part (#570)", async () => {
    const rules = {
      evaluated: [{ rule_id: "fr.a.b", status: "verified", objects: 2 }, { rule_id: "fr.a.c", status: "verified", objects: 0 }],
      not_evaluated: [],
      out_of_profile: [{ rule_id: "fr.stairs.new_dwelling", status: "verified", profiles: ["new_sale"], note_key: "checks-new-rental-not-checked" }],
    };
    const { container } = mount(backend(report({ findings: [], rules })));
    await waitFor(() => expect(container.querySelector("[data-checks-rules]")).toBeTruthy());
    const list = (id) => [...container.querySelectorAll(`[data-rules-list=${id}] li`)].map((l) => l.textContent.replace(/\s+/g, " ").trim());
    expect(list("no-object")).toEqual(["fr.a.c"]);
    expect(list("out-of-profile")).toEqual([expect.stringContaining("fr.stairs.new_dwelling")]);
    expect(list("out-of-profile")[0]).toContain("profil : Neuf vendu");
    expect(container.querySelector("[data-rules-note]").textContent).toBe("Escalier d'une maison neuve louée : non contrôlé");
    expect(container.querySelector("[data-checks-empty]")).toBeTruthy();
    const none = mount(backend(report({ findings: [], rules, warnings: [{ code: "no_regulatory_check", jurisdiction: "ZZ" }] })));
    await waitFor(() => expect(none.container.querySelector("[data-rules-evaluated]")?.textContent).toBe("Conseils comparés : 1"));
    expect(none.container.querySelector("[data-checks-empty]")).toBeNull();
  });

  it("profil réglementaire lu et choisi dans le panneau (#570)", async () => {
    const b = backend();
    const { container } = mount(b);
    const sel = container.querySelector("[data-checks-profile]");
    await waitFor(() => expect(sel.value).toBe("renovation"));
    for (const [value, profile] of [["new_sale", "new_sale"], ["", null]]) {
      sel.value = value;
      await fireEvent.change(sel);
      await waitFor(() => expect(b.commands()).toContainEqual(["project.regulatory.set", { profile }]));
    }
  });

  it("résultat de rules.check : propriété, valeurs et unité lisibles (#570)", () => {
    const text = message(t, { message_key: "finding-below-min", params: { property: "riser_height", value: 214.2857, limit: 180, unit: "mm" } }, "fr");
    expect(text).toBe("Hauteur de marche vaut 214,3 mm, sous le minimum de 180 mm.");
  });

  it("écart électrique : nombres dans la langue, pièce ou circuit nommé (S08.4)", () => {
    const f = { message_key: "elec-check-finding-section", params: { name: "C2", value: 1.5, limit: 2.5 } };
    expect(message((key, p) => `${key} ${p.name} ${p.value} ${p.limit}`, f, "fr")).toBe("elec-check-finding-section C2 1,5 2,5");
  });

  it("filtre par source et contrôles en échec", async () => {
    const { container } = mount(backend(report({ failed_checks: [{ source: "kitchen.check", code: "level_not_found" }] })));
    await waitFor(() => expect(container.querySelectorAll("[data-finding-pick]")).toHaveLength(5));
    expect(container.querySelector("[data-checks-failed=\"kitchen.check\"]")).toBeTruthy();
    const sel = container.querySelector("[data-checks-source]");
    sel.value = "plumb.check";
    await fireEvent.change(sel);
    await waitFor(() => expect(container.querySelectorAll("[data-finding-pick]")).toHaveLength(1));
  });

  it("éléments hors de la face finie : « Reposer » lance lining.refit, absent sinon", async () => {
    const off = f("warning", { source: "lining.check", message_key: "checks-lining-off-face", params: { value: 2 }, rule_id: undefined, rule_status: undefined });
    const b = backend(report({ findings: [off] }));
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelector("[data-lining-refit]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-lining-refit]"));
    await waitFor(() => expect(b.commands()).toContainEqual(["lining.refit", {}]));
    const none = mount(backend());
    await waitFor(() => expect(none.container.querySelectorAll("[data-finding-pick]").length).toBeGreaterThan(0));
    expect(none.container.querySelector("[data-lining-refit]")).toBeNull();
  });

  it("bySeverity garde l'ordre erreur, avertissement, conseil", () => {
    expect(bySeverity([f("advice"), f("error")]).map((g) => g.severity)).toEqual(["error", "advice"]);
  });

  it("onglet Décence : un résultat par lot, valeurs mesurées et seuils (S05.4/REQ-04, REQ-05)", async () => {
    const b = backend();
    const { container } = mount(b);
    await fireEvent.click(container.querySelector("[data-checks-tab=decency]"));
    await waitFor(() => expect(container.querySelectorAll("[data-decency-dwelling]")).toHaveLength(2));
    expect(container.querySelector("[data-decency-dwelling=LOT1]").dataset.decencyOk).toBe("true");
    expect(container.querySelector("[data-decency-dwelling=LOT2]").dataset.decencyOk).toBe("false");
    const area = container.querySelector("[data-decency-room=R2] [data-decency-criterion=area]").textContent;
    expect(area).toContain(measure(7, "m2", "fr"));
    expect(area).toContain(`min. ${measure(9, "m2", "fr")}`);
    expect(measure(7, "m2", "fr")).toBe("7,00 m²");
    // REQ-07, REQ-08 : informations affichées sans masquer les résultats.
    expect([...container.querySelectorAll("[data-decency-warning]")].map((p) => p.textContent)).toEqual([
      "Règle fr.decence.main_room non vérifiée", "Profil autre que location",
      "Hauteur du niveau (Séjour, Studio)",
    ]);
    await fireEvent.click(container.querySelector("[data-decency-room=R2] button"));
    await waitFor(() => expect(b.commands()).toContainEqual(["selection.set", { object_ids: ["R2"] }]));
  });

  it("onglet Décence : pays sans règle annoncé, onglet absent en mode simple (S05.4)", async () => {
    const none = { rule_ids: [], sources: [], dwellings: [], warnings: [{ code: "rule_missing_for_country" }] };
    const { container } = mount(backend(report(), none));
    await fireEvent.click(container.querySelector("[data-checks-tab=decency]"));
    await waitFor(() => expect(container.querySelector("[data-decency-warning]")?.textContent).toBe("Aucune règle de décence"));
    const simple = mount(backend(), { status: { ...appState().status, mode: "simple" } });
    await waitFor(() => expect(simple.container.querySelector("[data-checks-source]")).toBeTruthy());
    expect(simple.container.querySelector("[data-checks-tab]")).toBeNull();
  });
});
