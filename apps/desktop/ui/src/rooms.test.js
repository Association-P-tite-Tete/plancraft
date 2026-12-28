// S24.7 : panneau Pièces, surfaces et lots. Les surfaces affichées sont celles des commandes
// (INV-7) ; les appels du panneau passent par `ui_call` (S24.2).
import { describe, it, expect } from "vitest";
import { render, waitFor, fireEvent } from "@testing-library/svelte";
import RoomsPanel from "./panels/RoomsPanel.svelte";
import { setBackend } from "./lib/api.js";
import { translator } from "./lib/i18n.js";
import { appState, strings } from "./fixtures.js";
import { m2, groups, createLot, coefficient } from "../../../shared/ui/rooms/rooms.js";

const texts = {
  ...strings,
  "panel-rooms-empty": "Aucune pièce fermée sur ce niveau",
  "panel-rooms-total": "Total du niveau",
  "room-usage-kitchen": "Cuisine",
  "room-usage-bedroom": "Chambre",
  "lot-kind-dwelling": "Logement",
  "lot-kind-cellar": "Cave",
  "warning-height-assumed": "Hauteur du niveau prise par défaut.",
  "warning-rule-unverified": "La règle « { $rule_id } » n'est pas encore vérifiée.",
  "panel-rooms-unverified-badge": "non vérifiée",
  "panel-shares-not-closed": "Lot { $number }, { $name } : non comptée",
  "panel-lots-create": "Créer le lot ({ $count } pièce(s))",
};
const t = translator(texts);

const room = (id, name, floor, habitable, extra = {}) => ({
  room_id: id, name, floor_mm2: floor, habitable_mm2: habitable, exclusions: [], ...extra,
});

function surfaceReport({ phase = "projected", levels = ["L1"], verified = true } = {}) {
  const k = phase === "existing" ? 0.5 : 1;
  const all = {
    L0: {
      level_id: "L0", name: "Rez-de-chaussée",
      rooms: [room("R1", "Cuisine", 12e6 * k, 12e6 * k), room("R2", "Séjour", 25.5e6 * k, 25.5e6 * k)],
      totals: { floor_mm2: 37.5e6 * k, habitable_mm2: 37.5e6 * k },
    },
    L1: {
      level_id: "L1", name: "Étage",
      rooms: [room("R3", "Pièce 3", 10e6 * k, 8.25e6 * k), room("R4", "Chambre", 11e6 * k, 11e6 * k)],
      totals: { floor_mm2: 21e6 * k, habitable_mm2: 19.25e6 * k },
    },
  };
  return {
    rule: { id: "fr.surface.habitable", country: "fr", verified },
    phase,
    levels: levels.map((l) => all[l]),
    totals: { floor_mm2: 58.5e6 * k, habitable_mm2: 56.75e6 * k },
    warnings: [
      { code: "height_assumed", room_id: "R3" },
      ...(verified ? [] : [{ code: "rule_unverified", rule_id: "fr.surface.habitable" }]),
    ],
  };
}

const roomList = {
  rooms: [
    { room_id: "R1", level_id: "L0", name: "Cuisine", usage: "kitchen" },
    { room_id: "R2", level_id: "L0", name: "Séjour" },
    { room_id: "R3", level_id: "L1", name: "Pièce 3" },
    { room_id: "R4", level_id: "L1", name: "Chambre", usage: "bedroom" },
  ],
};

const lotReport = {
  lots: [
    {
      lot_id: "LOT1", number: "1", kind: "dwelling", color: "#3366cc",
      levels: [{ level_id: "L1", level_name: "Étage", rooms: [room("R3", "Pièce 3", 10e6, 8.25e6)], floor_mm2: 10e6, habitable_mm2: 8.25e6 }],
      floor_mm2: 10e6, habitable_mm2: 8.25e6,
    },
    {
      lot_id: "LOT2", number: "2", kind: "cellar", color: "#999999",
      levels: [{ level_id: "L0", level_name: "Rez-de-chaussée", rooms: [room("R2", "Séjour", 25.5e6)], floor_mm2: 25.5e6 }],
      floor_mm2: 25.5e6,
    },
  ],
  unassigned_rooms: [{ room_id: "R1", level_id: "L0", name: "Cuisine" }],
};

const sharesReport = (base, over = {}) => ({
  base,
  total: base,
  warnings: [],
  lots: [
    {
      lot_id: "LOT1", number: "1", name: "Studio", floor_mm2: 50e6, rooms_weighted_mm2: 45e6, coefficient: 1.05, weighted_mm2: 47.25e6, shares: base * 0.6,
      rooms: [
        { room_id: "R3", name: "Chambre", usage: "bedroom", floor_mm2: 40e6, coefficient: 1, weighted_mm2: 40e6 },
        { room_id: "R5", name: "Cave", usage: "cellar", floor_mm2: 10e6, coefficient: 0.5, weighted_mm2: 5e6 },
      ],
    },
    {
      lot_id: "LOT2", number: "2", floor_mm2: 31.5e6, rooms_weighted_mm2: 31.5e6, coefficient: 1, weighted_mm2: 31.5e6, shares: base * 0.4,
      rooms: [{ room_id: "R4", name: "Pièce", floor_mm2: 31.5e6, coefficient: 1, weighted_mm2: 31.5e6 }],
    },
  ],
  ...over,
});

const describeOut = {
  "room.update": { input_schema: { $defs: { RoomUsage: { enum: ["kitchen", "bedroom"] } } } },
  "lot.create": { input_schema: { $defs: { LotKind: { enum: ["dwelling", "cellar"] } } } },
};

/** Coquille de test : chaque `ui_call` est noté et reçoit une sortie de commande fictive. */
function backend({ verified = true, empty = false, fail = null, shares = {} } = {}) {
  const calls = [];
  return {
    calls,
    commands: () => calls.filter(([c]) => c === "ui_call").map(([, a]) => [a.command, a.args]),
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd !== "ui_call") return null;
      const a = args.args ?? {};
      if (fail === args.command) throw new Error("refusé");
      switch (args.command) {
        case "surface.report": {
          if (empty) return { phase: "projected", levels: [{ level_id: "L1", name: "Étage", rooms: [], totals: { floor_mm2: 0 } }], warnings: [] };
          return surfaceReport({ phase: a.phase, levels: a.level_id ? [a.level_id] : ["L0", "L1"], verified });
        }
        case "room.list":
          // Comme le registre : `room.list` ne connaît pas `projected`.
          if (!["existing", "demolition", "project", "overlay", undefined].includes(a.phase)) throw new Error("invalid_input /phase");
          return { rooms: roomList.rooms.filter((r) => !a.level_id || r.level_id === a.level_id) };
        case "lot.report":
          return lotReport;
        case "shares.compute":
          return sharesReport(a.base, shares);
        case "shares.export":
          return { path: a.path, rows: 2 };
        case "command.describe":
          return describeOut[a.name];
        case "lot.create":
          return { lot_id: "LOT3" };
        default:
          return {};
      }
    },
  };
}

function mount(b, over = {}) {
  setBackend(b);
  const runs = [];
  const run = async (p) => {
    runs.push(p);
    try {
      await p;
    } catch {
      /* la coquille affiche l'erreur */
    }
  };
  return { ...render(RoomsPanel, { state: appState(over), t, run }), runs };
}

const rows = (c) => [...c.querySelectorAll("[data-room]")].map((r) => r.dataset.room);

describe("panneau Pièces", () => {
  it("liste les pièces du niveau actif avec les surfaces de surface.report (REQ-01)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(rows(container)).toEqual(["R3", "R4"]));
    expect(b.commands()).toContainEqual(["surface.report", { level_id: "L1", phase: "projected" }]);
    expect(b.commands()).toContainEqual(["room.list", { level_id: "L1", phase: "project" }]);
    const r3 = container.querySelector("[data-room=R3]");
    expect(r3.querySelector("[data-room-floor]").textContent.trim()).toBe(m2(10e6, "fr"));
    expect(r3.querySelector("[data-room-habitable]").textContent.trim()).toBe(m2(8.25e6, "fr"));
    expect(m2(8.25e6, "fr")).toMatch(/^8,25\s?m²$/);
    expect(container.querySelector("[data-room-usage=R4]").value).toBe("bedroom");
  });

  it("tous les niveaux : groupes par niveau avec le total du rapport (REQ-02)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(rows(container)).toHaveLength(2));
    await fireEvent.click(container.querySelector("[data-rooms-all]"));
    await waitFor(() => expect(rows(container)).toEqual(["R1", "R2", "R3", "R4"]));
    expect(b.commands()).toContainEqual(["surface.report", { phase: "projected" }]);
    const totals = [...container.querySelectorAll("[data-rooms-total]")].map((r) => r.textContent);
    expect(totals[0]).toContain(m2(37.5e6, "fr"));
    expect(totals[1]).toContain(m2(19.25e6, "fr"));
    expect([...container.querySelectorAll("caption")].map((c) => c.textContent)).toEqual(["Rez-de-chaussée", "Étage"]);
  });

  it("un clic sur une pièce la sélectionne et cadre la vue plan (REQ-03)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelector("[data-room-select=R4]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-room-select=R4]"));
    await waitFor(() => expect(b.commands()).toContainEqual(["view.fit", { view_id: "plan", object_ids: ["R4"] }]));
    const names = b.commands().map(([c]) => c);
    expect(names.indexOf("selection.set")).toBeLessThan(names.indexOf("view.fit"));
    expect(b.commands()).toContainEqual(["selection.set", { object_ids: ["R4"] }]);
  });

  it("changer l'usage ou le nom appelle room.update avec ce seul champ (REQ-04)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(container.querySelector("[data-room-usage=R3] option[value=bedroom]")).toBeTruthy());
    const usage = container.querySelector("[data-room-usage=R3]");
    usage.value = "bedroom";
    await fireEvent.change(usage);
    expect(b.commands()).toContainEqual(["room.update", { room_id: "R3", usage: "bedroom" }]);
    await fireEvent.dblClick(container.querySelector("[data-room-select=R3]"));
    const input = container.querySelector("[data-room-name-input]");
    // Le champ prend le clavier, nom choisi : on tape sans cliquer de nouveau.
    await waitFor(() => expect(document.activeElement).toBe(input));
    expect(input.selectionEnd - input.selectionStart).toBe(input.value.length);
    await fireEvent.input(input, { target: { value: "Bureau" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await fireEvent.blur(input);
    const renames = b.commands().filter(([c, i]) => c === "room.update" && i.name);
    expect(renames).toEqual([["room.update", { room_id: "R3", name: "Bureau" }]]);
    const name = () => container.querySelector("[data-room-select=R3]");
    await waitFor(() => expect(document.activeElement).toBe(name()));
    // Échap renonce, et rend aussi le focus au nom.
    await fireEvent.dblClick(name());
    const again = container.querySelector("[data-room-name-input]");
    await fireEvent.input(again, { target: { value: "Autre" } });
    await fireEvent.keyDown(again, { key: "Escape" });
    await waitFor(() => expect(document.activeElement).toBe(name()));
    expect(b.commands().filter(([c, i]) => c === "room.update" && i.name)).toHaveLength(1);
    expect(container.querySelector("[data-room-usage=R3] option[value=bedroom]").textContent).toBe("Chambre");
  });

  it("affiche l'avertissement traduit d'une pièce (REQ-05)", async () => {
    const { container } = mount(backend());
    await waitFor(() => expect(container.querySelector("[data-room=R3] [data-room-warning=height_assumed]")).toBeTruthy());
    expect(container.querySelector("[data-room=R3] [data-room-warning]").textContent).toContain("Hauteur du niveau prise par défaut.");
    expect(container.querySelector("[data-room=R4] [data-room-warning]")).toBeNull();
  });

  it("relit surface.report pour la phase choisie (REQ-06)", async () => {
    const b = backend();
    const { container } = mount(b);
    await waitFor(() => expect(rows(container)).toHaveLength(2));
    const phase = container.querySelector("[data-rooms-phase]");
    phase.value = "existing";
    await fireEvent.change(phase);
    await waitFor(() =>
      expect(container.querySelector("[data-room=R4] [data-room-floor]").textContent.trim()).toBe(m2(5.5e6, "fr")),
    );
    expect(b.commands()).toContainEqual(["surface.report", { level_id: "L1", phase: "existing" }]);
    expect(b.commands()).toContainEqual(["room.list", { level_id: "L1", phase: "existing" }]);
  });

  it("onglet Lots : une ligne par lot, surfaces de lot.report (REQ-07)", async () => {
    const { container } = mount(backend());
    await fireEvent.click(container.querySelector("[data-rooms-tab=lots]"));
    await waitFor(() => expect(container.querySelectorAll("[data-lot]")).toHaveLength(2));
    const lot1 = container.querySelector("[data-lot=LOT1]");
    expect(lot1.querySelector("[data-lot-floor]").textContent).toBe(m2(10e6, "fr"));
    expect(lot1.querySelector("[data-lot-habitable]").textContent).toBe(m2(8.25e6, "fr"));
    expect(lot1.querySelector("[data-lot-rooms]").textContent).toBe("Pièce 3");
    expect(container.querySelector("[data-lot=LOT2]").textContent).toContain("Cave");
    expect(container.querySelector("[data-lots-unassigned]").textContent).toContain("Cuisine");
  });

  it("crée un lot des pièces cochées en une seule opération (REQ-08)", async () => {
    const b = backend();
    const { container } = mount(b, {});
    await waitFor(() => expect(rows(container)).toHaveLength(2));
    for (const id of ["R3", "R4"]) await fireEvent.click(container.querySelector(`[data-room=${id}] input[type=checkbox]`));
    await fireEvent.click(container.querySelector("[data-rooms-tab=lots]"));
    await waitFor(() => expect(container.querySelector("[data-lot-kind] option[value=cellar]")).toBeTruthy());
    expect(container.querySelector("[data-lot-create]").textContent).toContain("2 pièce(s)");
    await fireEvent.input(container.querySelector("[data-lot-number]"), { target: { value: " 3 " } });
    await fireEvent.submit(container.querySelector("[data-lot-form]"));
    await waitFor(() => expect(b.commands().map(([c]) => c)).toContain("history.end_group"));
    const seq = b.commands().map(([c]) => c).filter((c) => c.startsWith("history.") || c.startsWith("lot.c") || c === "lot.assign_rooms");
    expect(seq).toEqual(["history.begin_group", "lot.create", "lot.assign_rooms", "history.end_group"]);
    expect(b.commands()).toContainEqual(["lot.create", { number: "3", kind: "dwelling" }]);
    expect(b.commands()).toContainEqual(["lot.assign_rooms", { lot_id: "LOT3", room_ids: ["R3", "R4"] }]);
  });

  it("un rattachement refusé annule la création du lot (REQ-08)", async () => {
    const b = backend({ fail: "lot.assign_rooms" });
    setBackend(b);
    const { api } = await import("./lib/api.js");
    await expect(createLot(api.call, { number: "4", kind: "dwelling", roomIds: ["X"] })).rejects.toThrow("refusé");
    expect(b.commands().map(([c]) => c)).toEqual([
      "history.begin_group", "lot.create", "lot.assign_rooms", "history.end_group", "history.undo",
    ]);
  });

  it("marque les surfaces habitables d'une règle non vérifiée (REQ-11)", async () => {
    const { container } = mount(backend({ verified: false }));
    await waitFor(() => expect(container.querySelectorAll("[data-rule-unverified]")).toHaveLength(2));
    expect(container.querySelector("[data-rooms-warning=rule_unverified]").textContent).toContain("fr.surface.habitable");
    const ok = mount(backend());
    await waitFor(() => expect(rows(ok.container)).toHaveLength(2));
    expect(ok.container.querySelector("[data-rule-unverified]")).toBeNull();
  });

  it("état vide traduit sans pièce fermée (REQ-12)", async () => {
    const { container } = mount(backend({ empty: true }));
    await waitFor(() => expect(container.querySelector("[data-rooms-empty]")).toBeTruthy());
    expect(container.querySelector("[data-rooms-empty]").textContent).toContain("Aucune pièce fermée");
  });

  async function openShares(b, over) {
    const m = mount(b, over);
    await waitFor(() => expect(m.container.querySelector("[data-rooms-tab=shares]")).toBeTruthy());
    await fireEvent.click(m.container.querySelector("[data-rooms-tab=shares]"));
    return m;
  }

  it("onglet Tantièmes : surfaces pondérées et tantièmes de shares.compute (REQ-10)", async () => {
    const b = backend();
    const { container } = await openShares(b);
    await waitFor(() => expect(container.querySelectorAll("[data-shares-lot]")).toHaveLength(2));
    const lot1 = container.querySelector("[data-shares-lot=LOT1]");
    expect(lot1.querySelector("[data-shares-weighted]").textContent).toBe(m2(47.25e6, "fr"));
    expect(lot1.querySelector("[data-shares-value]").textContent).toBe("600");
    expect(lot1.querySelector("[data-shares-situation]").value).toBe("1,05");
    expect(container.querySelector("[data-shares-total]").textContent).toBe("1000");
    // Usages présents dans les lots seulement ; une pièce sans usage n'a pas de coefficient à régler.
    expect([...container.querySelectorAll("[data-shares-usage]")].map((i) => [i.dataset.sharesUsage, i.value])).toEqual([
      ["bedroom", "1"], ["cellar", "0,5"],
    ]);
    const base = container.querySelector("[data-shares-base]");
    await fireEvent.change(base, { target: { value: "10000" } });
    await waitFor(() => expect(container.querySelector("[data-shares-total]").textContent).toBe("10000"));
    expect(b.commands()).toContainEqual(["shares.compute", { base: 10000 }]);
  });

  it("coefficients modifiés un par un, champ vidé = valeur fournie (S05.8/REQ-01, REQ-03)", async () => {
    const b = backend();
    const { container } = await openShares(b);
    await waitFor(() => expect(container.querySelector("[data-shares-usage=cellar]")).toBeTruthy());
    const cellar = container.querySelector("[data-shares-usage=cellar]");
    await fireEvent.change(cellar, { target: { value: "0,4" } });
    expect(b.commands()).toContainEqual(["weighting.set", { room_types: { cellar: 0.4 } }]);
    await fireEvent.change(cellar, { target: { value: "" } });
    expect(b.commands()).toContainEqual(["weighting.set", { room_types: { cellar: null } }]);
    const situation = container.querySelector("[data-shares-lot=LOT2] [data-shares-situation]");
    await fireEvent.change(situation, { target: { value: "1.1" } });
    expect(b.commands()).toContainEqual(["weighting.set", { lots: { LOT2: 1.1 } }]);
    const before = b.commands().filter(([c]) => c === "weighting.set").length;
    await fireEvent.change(cellar, { target: { value: "abc" } });
    expect(cellar.value).toBe("0,5");
    expect(b.commands().filter(([c]) => c === "weighting.set")).toHaveLength(before);
    expect([coefficient(" 1,05 "), coefficient(""), coefficient("x")]).toEqual([1.05, null, undefined]);
  });

  it("pièce non fermée et surfaces nulles signalées, total réel (S05.8)", async () => {
    const warnings = [{ code: "room_not_closed", lot_id: "LOT1", number: "1", room_id: "R9", name: "Bureau" }, { code: "no_weighted_area" }];
    const { container } = await openShares(backend({ shares: { total: 0, warnings } }));
    await waitFor(() => expect(container.querySelectorAll("[data-shares-warning]")).toHaveLength(2));
    expect(container.querySelector("[data-shares-warning=room_not_closed]").textContent).toBe("Lot 1, Bureau : non comptée");
    expect(container.querySelector("[data-shares-total]").textContent).toBe("0");
    expect(container.querySelector("[data-shares-export]").disabled).toBe(true);
    // Les coefficients restent modifiables pour sortir de la situation.
    expect(container.querySelector("[data-shares-situation]")).toBeTruthy();
  });

  it("mode simple : tantièmes en lecture seule (S05.8)", async () => {
    const { container } = await openShares(backend(), { status: { ...appState().status, mode: "simple" } });
    await waitFor(() => expect(container.querySelectorAll("[data-shares-lot]")).toHaveLength(2));
    expect(container.querySelector("[data-shares-lot=LOT1]").textContent).toContain("1,05");
    expect(container.querySelector("[data-shares-situation], [data-shares-usage], [data-shares-export]")).toBeNull();
  });

  it("export du tableau des tantièmes (S05.8/REQ-06)", async () => {
    const b = backend();
    const { container } = await openShares(b);
    await waitFor(() => expect(container.querySelector("[data-shares-export]").disabled).toBe(false));
    await fireEvent.click(container.querySelector("[data-shares-export]"));
    expect(b.commands()).toContainEqual(["shares.export", { path: "tantiemes.xlsx", format: "xlsx", base: 1000 }]);
  });

  it("un lot sans pièce affiche le refus à la place du tableau (S05.8/REQ-07)", async () => {
    const { container } = await openShares(backend({ fail: "shares.compute" }));
    await waitFor(() => expect(container.querySelector("[data-shares-error]")?.textContent).toBe("refusé"));
    expect(container.querySelector("[data-shares-lot]")).toBeNull();
  });

  it("les totaux viennent du rapport, sans addition (INV-7)", () => {
    const report = surfaceReport({ levels: ["L1"] });
    report.levels[0].totals.floor_mm2 = 99e6;
    expect(groups(report, roomList.rooms)[0].totals.floor_mm2).toBe(99e6);
  });
});
