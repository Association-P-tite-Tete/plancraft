// S24.13 : panneau Conformité. Résultats de `checks.run`, explication par `rules.explain`,
// appels par `ui_call` (S24.2).
import { describe, it, expect, vi } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import ChecksPanel from "./panels/ChecksPanel.svelte";
import { setBackend } from "./lib/api.js";
import { translator } from "./lib/i18n.js";
import { appState, strings } from "./fixtures.js";
import { bySeverity, throttle } from "../../../shared/ui/checks/checks.js";

const texts = {
  ...strings,
  "panel-checks-severity-error": "Erreurs",
  "panel-checks-severity-warning": "Avertissements",
  "panel-checks-severity-advice": "Conseils",
  "checks-rule-unverified": "Règle non vérifiée",
  "checks-stair-riser-too-high": "Hauteur de marche de { $value } mm, au-dessus de { $limit } mm.",
  "checks-plumb-counter-slope": "Contre-pente de { $value } %",
  "checks-no-regulatory-check": "Aucune règle pour la juridiction { $jurisdiction }",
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

function backend(out = report()) {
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

  it("bySeverity garde l'ordre erreur, avertissement, conseil", () => {
    expect(bySeverity([f("advice"), f("error")]).map((g) => g.severity)).toEqual(["error", "advice"]);
  });
});
