// S24.12 : panneau Métrés et estimation. Les montants et quantités affichés sont ceux des
// commandes ; les appels passent par `ui_call` (S24.2).
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import TakeoffPanel from "./panels/TakeoffPanel.svelte";
import { setBackend } from "./lib/api.js";
import { translator } from "./lib/i18n.js";
import { appState, strings } from "./fixtures.js";
import { money, cents, frozenInfo, toFreeze, priceInput } from "../../../shared/ui/takeoff/takeoff.js";

const texts = {
  ...strings,
  "panel-takeoff-ungrouped": "Sans groupe",
  "panel-estimate-price-missing": "sans prix",
  "panel-estimate-frozen-on": "figé le { $date }",
  "panel-estimate-frozen-delta": "(bibliothèque : { $delta } d'écart)",
  "panel-estimate-freeze-confirm": "Copier { $count } prix ?",
  "panel-estimate-frozen-done": "{ $count } prix figés.",
  "export-dialog-written-file": "« { $file } » enregistré.",
};
const t = translator(texts);

const takeoffOut = (by) => ({
  lines: [],
  totals:
    by === "room"
      ? [
          { group: { room_id: "R1" }, category: "partition", name: "Cloison · Plaque de plâtre", quantity: 10, unit: "m2", object_ids: ["W1", "W2"] },
          { group: { room_id: "R2" }, category: "floor_covering", name: "Revêtement de sol · Parquet", quantity: 12.5, unit: "m2", object_ids: ["R2"] },
        ]
      : [
          { group: { lot_id: "LOT1" }, category: "partition", name: "Cloison · Plaque de plâtre", quantity: 10, unit: "m2", object_ids: ["W1", "W2"] },
          { group: {}, label: "Peinture murs séjour", name: "Peinture murs séjour", category: "finish", quantity: 31.2, unit: "m2", object_ids: ["W3", "W4"] },
        ],
  recomputed: 0,
});

const line = (id, extra) => ({
  line_id: id, category: "partition", description_key: "takeoff-category-partition", name: "Cloison", kind: "code_interne", quantity: 10, unit: "m2",
  unit_price_cents: 0, margin_pct: 0, total_ht_cents: 0, vat_rate: 0, trade: "drywall", level_id: "L1", ...extra,
});

function estimateOut(margin = 0) {
  const k = 1 + margin / 100;
  return {
    lines: [
      line("l1", { code: "CLO-BA13", price_label: "Placo BA13", price_source: "user", unit_price_cents: 2500, total_ht_cents: Math.round(25000 * k), vat_rate: 10 }),
      line("l2", { code: "PEINT", price_label: "Peinture", price_source: "project", unit_price_cents: 1200, total_ht_cents: Math.round(12000 * k), vat_rate: 20 }),
      line("l3", { category: "floor_covering", kind: undefined, name: "Revêtement de sol · Parquet", material_id: "parquet" }),
    ],
    totals: {
      ht_cents: Math.round(37000 * k),
      vat_by_rate: [
        { vat_rate: 10, base_ht_cents: 25000, vat_cents: 2500 },
        { vat_rate: 20, base_ht_cents: 12000, vat_cents: 2400 },
      ],
      ttc_cents: Math.round(37000 * k) + 4900,
    },
    warnings: [{ code: "price_missing", message_key: "warning-price-missing", line_id: "l3" }],
  };
}

function backend({ failFreeze = false } = {}) {
  const calls = [];
  return {
    calls,
    commands: () => calls.filter(([c]) => c === "ui_call").map(([, a]) => [a.command, a.args]),
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd !== "ui_call") return null;
      const a = args.args ?? {};
      switch (args.command) {
        case "takeoff.compute":
          return takeoffOut(a.group_by?.[0]);
        case "room.list":
          return { rooms: [{ room_id: "R1", name: "Séjour" }, { room_id: "R2", name: "Cuisine" }] };
        case "lot.report":
          return { lots: [{ lot_id: "LOT1", number: "1", name: "Appartement" }], unassigned_rooms: [] };
        case "estimate.build":
          return estimateOut(a.margin_pct ?? 0);
        case "pricebook.list":
          return a.scope === "project"
            ? { items: [{ code: "PEINT", unit_price_cents: 1200, copied_on: "2026-12-10" }] }
            : { items: [{ code: "PEINT", unit_price_cents: 1350 }, { code: "CLO-BA13", unit_price_cents: 2500 }] };
        case "pricebook.freeze":
          if (failFreeze) throw new Error("Aucun prix à figer");
          return { frozen: [{ code: "CLO-BA13", unit_price_cents: 2500, copied_on: "2026-12-19" }], skipped: [] };
        case "estimate.export":
        case "takeoff.export":
          return { path: a.path, rows: 3 };
        default:
          return {};
      }
    },
  };
}

function mount(b) {
  setBackend(b);
  const run = async (p) => {
    try {
      await p;
    } catch {
      /* affiché par la coquille */
    }
  };
  return render(TakeoffPanel, { state: appState(), t, run });
}

async function estimateTab(container) {
  await fireEvent.click(container.querySelector("[data-takeoff-tab=estimate]"));
  await waitFor(() => expect(container.querySelectorAll("[data-estimate-line]")).toHaveLength(3));
}

describe("panneau Métrés", () => {
  it("affiche les totaux de takeoff.compute groupés par lot (REQ-01)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelectorAll("[data-takeoff-row]")).toHaveLength(2));
    expect(b.commands()).toContainEqual(["takeoff.compute", { locale: "fr", group_by: ["lot"] }]);
    const groups = [...container.querySelectorAll("caption")].map((c) => c.textContent);
    expect(groups).toEqual(["1 · Appartement", "Sans groupe"]);
    // Le nom vient de la commande, jamais du code de la sorte (#743).
    const rows = [...container.querySelectorAll("[data-takeoff-row] button")].map((n) => n.textContent.trim());
    expect(rows).toEqual(["Cloison · Plaque de plâtre", "Peinture murs séjour"]);
  });

  it("change de regroupement en rappelant takeoff.compute (REQ-02)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelectorAll("[data-takeoff-row]")).toHaveLength(2));
    const sel = container.querySelector("[data-takeoff-group-by]");
    sel.value = "room";
    await fireEvent.change(sel);
    await waitFor(() => expect([...container.querySelectorAll("caption")].map((c) => c.textContent)).toEqual(["Séjour", "Cuisine"]));
    expect(b.commands()).toContainEqual(["takeoff.compute", { locale: "fr", group_by: ["room"] }]);
  });

  it("un clic sur une ligne sélectionne et cadre ses objets (REQ-12)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelectorAll("[data-takeoff-row] button")).toHaveLength(2));
    await fireEvent.click(container.querySelectorAll("[data-takeoff-row] button")[1]);
    await waitFor(() => expect(b.commands()).toContainEqual(["view.fit", { view_id: "plan", object_ids: ["W3", "W4"] }]));
    expect(b.commands()).toContainEqual(["selection.set", { object_ids: ["W3", "W4"] }]);
  });

  it("onglet Estimation : lignes, HT, TVA par taux et TTC (REQ-03)", async () => {
    const { container } = mount(backend());
    await estimateTab(container);
    const e = estimateOut();
    expect(container.querySelector("[data-total-ht]").textContent).toContain(money(e.totals.ht_cents));
    expect(container.querySelector("[data-vat-rate='10']").textContent).toContain(money(2500));
    expect(container.querySelector("[data-vat-rate='20']").textContent).toContain(money(2400));
    expect(container.querySelector("[data-total-ttc]").textContent).toContain(money(e.totals.ttc_cents));
    expect(container.querySelector("[data-estimate-line=l1] [data-line-total]").textContent).toBe(money(25000));
  });

  it("la marge relit estimate.build avec margin_pct (REQ-04)", async () => {
    const b = backend();
    const { container } = mount(b);
    await estimateTab(container);
    await fireEvent.input(container.querySelector("[data-margin]"), { target: { value: "15" } });
    await waitFor(() => expect(b.commands()).toContainEqual(["estimate.build", { locale: "fr", margin_pct: 15 }]));
    await waitFor(() =>
      expect(container.querySelector("[data-total-ht]").textContent).toContain(money(Math.round(37000 * 1.15))),
    );
    const writes = b.commands().filter(([c]) => !/(build|list|compute|report)$/.test(c));
    expect(writes).toEqual([]);
  });

  it("marque une ligne sans prix et enregistre un prix utilisateur (REQ-05, REQ-06)", async () => {
    const b = backend();
    const { container } = mount(b);
    await estimateTab(container);
    const l3 = container.querySelector("[data-estimate-line=l3]");
    expect(l3.querySelector("[data-price-missing]").textContent).toBe("sans prix");
    expect(l3.textContent).toContain("Revêtement de sol · Parquet");
    expect(container.textContent).not.toContain("code_interne");
    expect(container.querySelector("[data-estimate-line=l1] [data-price-missing]")).toBeNull();
    await fireEvent.input(l3.querySelector("[data-price-input]"), { target: { value: "42,50" } });
    await fireEvent.input(l3.querySelector("[data-vat-input]"), { target: { value: "20" } });
    await fireEvent.click(l3.querySelector("[data-price-save]"));
    const set = b.commands().find(([c]) => c === "pricebook.set");
    expect(set[1]).toMatchObject({ scope: "user", unit_price_cents: 4250, vat_rate: 20, category: "floor_covering", unit: "m2", material_id: "parquet" });
    expect(set[1].code).toBe("FLOOR_COVERING-PARQUET");
  });

  it("Figer les prix : confirmation avec le nombre, puis pricebook.freeze (REQ-07)", async () => {
    const b = backend();
    const { container } = mount(b);
    await estimateTab(container);
    await fireEvent.click(container.querySelector("[data-freeze]"));
    expect(container.querySelector("[data-freeze-confirm]").textContent).toContain("Copier 1 prix ?");
    expect(b.commands().some(([c]) => c === "pricebook.freeze")).toBe(false);
    await fireEvent.click(container.querySelector("[data-freeze-yes]"));
    await waitFor(() => expect(b.commands()).toContainEqual(["pricebook.freeze", {}]));
    await waitFor(() => expect(container.querySelector("[role=status]").textContent).toContain("1 prix figés."));
  });

  it("prix figé : date de copie et écart avec la bibliothèque (REQ-09)", async () => {
    const { container } = mount(backend());
    await estimateTab(container);
    const frozen = container.querySelector("[data-estimate-line=l2] [data-price-frozen]");
    expect(frozen.textContent).toContain("figé le 2026-12-10");
    expect(frozen.querySelector("[data-price-delta]").textContent).toContain(money(150));
    expect(container.querySelector("[data-estimate-line=l1] [data-price-frozen]")).toBeNull();
  });

  it("exporte l'onglet ouvert au format choisi (REQ-11)", async () => {
    const b = backend();
    const { container } = mount(b);
    await estimateTab(container);
    const fmt = container.querySelector("[data-export-format]");
    fmt.value = "ods";
    await fireEvent.change(fmt);
    await fireEvent.click(container.querySelector("[data-export]"));
    await waitFor(() => expect(b.commands()).toContainEqual(["estimate.export", { path: "estimation.ods", format: "ods" }]));
    await fireEvent.click(container.querySelector("[data-takeoff-tab=takeoff]"));
    await fireEvent.click(container.querySelector("[data-export]"));
    await waitFor(() =>
      expect(b.commands()).toContainEqual(["takeoff.export", { path: "metres.ods", format: "ods", group_by: ["lot"] }]),
    );
  });

  it("aides : centimes, prix à figer, écart", () => {
    expect(cents("42,50")).toBe(4250);
    expect(cents("7")).toBe(700);
    expect(cents("1,234")).toBeNull();
    expect(toFreeze(estimateOut())).toEqual(["CLO-BA13"]);
    expect(frozenInfo({ code: "X", price_source: "user" }, [], [])).toBeNull();
    expect(priceInput(line("z", { kind: undefined }), 100, 10)).toMatchObject({ code: "PARTITION", label: "Cloison" });
  });
});
