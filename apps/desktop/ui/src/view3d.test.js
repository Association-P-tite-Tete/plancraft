// S24.24 : outils de la vue 3D et soleil, pilotés avec un moteur factice.
import { describe, it, expect, vi } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import App from "./App.svelte";
import View3dTools from "../../../shared/ui/views/View3dTools.svelte";
import SunBar from "../../../shared/ui/views/SunBar.svelte";
import { latest } from "../../../shared/ui/views/latest.js";
import { setBackend } from "./lib/api.js";
import { appState, fakeBackend, view3dFixture, viewTabs } from "./fixtures.js";

const t = (key, params) => (params ? `${key} ${Object.values(params).join(" ")}` : key);
const LEVELS = [
  { level_id: "L0", name: "Rez-de-chaussée", elevation: 0 },
  { level_id: "L1", name: "Étage", elevation: 2800 },
];

function tools(view = {}, props = {}) {
  const call = vi.fn(async () => {});
  const r = render(View3dTools, { view: view3dFixture(view), levels: LEVELS, t, call, ...props });
  const press = (id) => fireEvent.click(r.container.querySelector(`[data-view3d-tool=${id}]`));
  const asked = () => call.mock.calls.map(([, a]) => a);
  return { ...r, call, press, asked };
}

describe("outils de la vue 3D (S24.24)", () => {
  it("REQ-01 : six outils nommés et Tout, avec un onglet 3D affiché ; aucun sur le plan seul", async () => {
    const views = { ...viewTabs(), view3d: view3dFixture() };
    setBackend(fakeBackend(appState({ views })));
    const shown = render(App, { panel: "views" });
    await waitFor(() => expect(shown.container.querySelector("[data-view3d-tools]")).toBeTruthy());
    const ids = [...shown.container.querySelectorAll("[data-view3d-tool]")].map((e) => e.dataset.view3dTool);
    expect(ids).toEqual(["all", "roof", "levels", "cut", "walk", "materials", "image"]);
    // Vue partagée : les filtres du plan restent à côté.
    expect(shown.container.querySelector("[data-trade-filter]")).toBeTruthy();
    shown.unmount();
    setBackend(fakeBackend(appState()));
    const plan = render(App, { panel: "views" });
    await waitFor(() => expect(plan.container.querySelector("[data-trade-filter]")).toBeTruthy());
    expect(plan.container.querySelector("[data-view3d-tools]")).toBeNull();
  });

  it("un autre document referme le réglage ouvert", async () => {
    const state = appState({ views: { ...viewTabs(), view3d: view3dFixture() } });
    setBackend(fakeBackend(state));
    const { container } = render(App, { panel: "views" });
    await waitFor(() => expect(container.querySelector("[data-view3d-tool=levels]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-view3d-tool=levels]"));
    expect(container.querySelector("[data-view3d-back]")).toBeTruthy();
    const next = { ...state, status: { ...state.status, doc: "doc-2" } };
    setBackend(fakeBackend(next));
    // Toute commande relit l'état.
    await fireEvent.click(container.querySelector("[data-view3d-level]"));
    await waitFor(() => expect(container.querySelector("[data-view3d-back]")).toBeNull());
  });

  it("REQ-02, REQ-05 : toit et visite basculent", async () => {
    const a = tools();
    await a.press("roof");
    await a.press("walk");
    await waitFor(() => expect(a.asked()).toEqual([{ view_id: "3d", show_roof: false }, { view_id: "3d", mode: "walk" }]));
    const b = tools({ mode: "walk" });
    await b.press("walk");
    expect(b.asked()).toEqual([{ view_id: "3d", mode: "orbit" }]);
  });

  it("REQ-03 : un clic retire un niveau, un autre le rend ; tous montrés : `null`", async () => {
    const a = tools();
    await a.press("levels");
    await fireEvent.click(a.container.querySelector("[data-view3d-level=L1]"));
    expect(a.asked()).toEqual([{ view_id: "3d", visible_levels: ["L0"] }]);
    const b = tools({ visible_levels: ["L0"] });
    expect(b.container.querySelector("[data-view3d-tool=levels]").textContent).toContain("1/2");
    await b.press("levels");
    await fireEvent.click(b.container.querySelector("[data-view3d-level=L1]"));
    expect(b.asked()).toEqual([{ view_id: "3d", visible_levels: null }]);
  });

  it("REQ-04 : couper part à 1,20 m du dernier niveau, le curseur règle la hauteur", async () => {
    const a = tools();
    await a.press("cut");
    expect(a.asked()).toEqual([{ view_id: "3d", cut_height_mm: 4000 }]);
    await a.rerender({ view: view3dFixture({ cut_height_mm: 4000 }) });
    const slider = a.container.querySelector("[data-view3d-cut]");
    expect(slider.getAttribute("aria-valuetext")).toContain("Étage 1");
    await fireEvent.input(slider, { target: { value: "3400" } });
    await waitFor(() => expect(a.asked().at(-1)).toEqual({ view_id: "3d", cut_height_mm: 3400 }));
    await fireEvent.click(a.container.querySelector("[data-view3d-uncut]"));
    await waitFor(() => expect(a.asked().at(-1)).toEqual({ view_id: "3d", cut_height_mm: null }));
  });

  it("REQ-04 : étage masqué, la coupe part du plus haut niveau montré", async () => {
    const a = tools({ visible_levels: ["L0"] });
    await a.press("cut");
    expect(a.asked()).toEqual([{ view_id: "3d", cut_height_mm: 1200 }]);
  });

  it("REQ-05 : Visiter donne le clavier à la vue, les flèches y vont ; en sortir le laisse au bouton", async () => {
    const state = appState({ views: { ...viewTabs(), view3d: view3dFixture() } });
    const backend = fakeBackend(state);
    setBackend(backend);
    const { container } = render(App, { panel: "views", viewKeys: true });
    await waitFor(() => expect(container.querySelector("[data-view3d-tool=walk]")).toBeTruthy());
    const button = container.querySelector("[data-view3d-tool=walk]");
    button.focus();
    await fireEvent.click(button);
    const keys = container.querySelector("[data-view-keys]");
    expect(document.activeElement).toBe(keys);
    await fireEvent.keyDown(document.activeElement, { key: "ArrowUp" });
    await waitFor(() => expect(backend.calls).toContainEqual(["ui_key", { key: "ArrowUp" }]));
    setBackend(fakeBackend({ ...state, views: { ...state.views, view3d: view3dFixture({ mode: "walk" }) } }));
    await fireEvent.keyDown(keys, { key: "ArrowUp" });
    await waitFor(() => expect(button.getAttribute("aria-pressed")).toBe("true"));
    button.focus();
    await fireEvent.click(button);
    expect(document.activeElement).toBe(button);
  });

  it("REQ-09 : Matières et Image HD, dans l'application", async () => {
    const views = { ...viewTabs(), view3d: view3dFixture() };
    const backend = fakeBackend(appState({ views }));
    setBackend(backend);
    const { container } = render(App, { panel: "views" });
    await waitFor(() => expect(container.querySelector("[data-view3d-tool=image]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-view3d-tool=image]"));
    await fireEvent.click(container.querySelector("[data-view3d-tool=materials]"));
    await waitFor(() => expect(backend.calls).toContainEqual(["ui_action", { name: "export_3d" }]));
    const layout = backend.calls.find(([c, a]) => c === "ui_call" && a.command === "ui.layout.set")[1].args;
    expect(layout.active.right).toBe("materials");
  });

  it("REQ-10 : Tout remet toit, niveaux et coupe", async () => {
    const a = tools({ show_roof: false, visible_levels: ["L0"], cut_height_mm: 1200 });
    expect(a.container.querySelector("[data-view3d-tool=all]").getAttribute("aria-pressed")).toBe("false");
    await a.press("all");
    expect(a.asked()).toEqual([
      { view_id: "3d", mode: "orbit", show_roof: true, visible_levels: null, cut_height_mm: null },
    ]);
  });

  it("le foyer suit le réglage ouvert et revient à son bouton ; le retour se nomme comme il s'affiche", async () => {
    const { container, press } = tools();
    await press("cut");
    await waitFor(() => expect(document.activeElement).toBe(container.querySelector("[data-view3d-cut]")));
    const back = () => container.querySelector("[data-view3d-back]");
    expect(back().getAttribute("aria-label")).toContain(back().textContent.trim());
    await fireEvent.click(back());
    await waitFor(() => expect(document.activeElement.dataset.view3dTool).toBe("cut"));
    await press("levels");
    await waitFor(() => expect(document.activeElement.dataset.view3dLevel).toBe("L0"));
    await fireEvent.click(back());
    await waitFor(() => expect(document.activeElement.dataset.view3dTool).toBe("levels"));
  });

  it("navigateur : outils visibles, sans effet possible", () => {
    const a = tools({}, { idle: true });
    expect([...a.container.querySelectorAll("button")].every((b) => b.disabled)).toBe(true);
  });
});

describe("soleil de la vue 3D (S24.24)", () => {
  const bar = (view, props = {}) => {
    const call = vi.fn(async () => {});
    return { call, ...render(SunBar, { view: view3dFixture(view), t, call, ...props }) };
  };

  // Instants montrés, et `null` pour une fin de geste : le cœur écrit alors le dernier montré.
  const sent = (call) => call.mock.calls.map(([, a]) => a.sun_preview);
  const ends = (call) => sent(call).filter((s) => s === null).length;
  const ended = (call, instant) => waitFor(() => expect(sent(call).slice(-2)).toEqual([instant, null]));
  const drag = async (slider, ...values) => {
    await fireEvent.pointerDown(slider);
    for (const m of values) await fireEvent.input(slider, { target: { value: String(m) } });
  };

  it("REQ-06, REQ-07 : glisser montre sans finir, relâcher finit une fois", async () => {
    const { container, call } = bar({ sun: "2026-06-21T08:00:00" }, { doc: "d1" });
    const slider = container.querySelector("[data-sun-time]");
    expect(slider.value).toBe("480");
    await drag(slider, 600, 900, 1155);
    expect(container.querySelector("[data-sun-clock]").textContent).toBe("19:15");
    expect(ends(call)).toBe(0);
    await fireEvent.pointerUp(window);
    await ended(call, "2026-06-21T19:15");
    expect(call.mock.calls.at(-1)).toEqual(["view.3d.mode", { doc: "d1", view_id: "3d", sun_preview: null }]);
    expect(call.mock.calls.some(([c]) => c === "sun.set")).toBe(false);
  });

  it("relâcher pendant une demande : le dernier pas part avant la fin", async () => {
    const free = [];
    const call = vi.fn(() => new Promise((done) => free.push(done)));
    const { container } = bar({ sun: "2026-06-21T08:00:00" }, { call });
    await drag(container.querySelector("[data-sun-time]"), 600, 900);
    await fireEvent.pointerUp(window);
    for (let i = 0; i < 3; i += 1) {
      await waitFor(() => expect(free.length).toBe(i + 1));
      free[i]();
    }
    expect(sent(call)).toEqual(["2026-06-21T10:00", "2026-06-21T15:00", null]);
  });

  it("onglet 3D fermé pendant le geste : il se finit", async () => {
    const { container, call, rerender } = bar({ sun: "2026-06-21T08:00:00" });
    await drag(container.querySelector("[data-sun-time]"), 600);
    await rerender({ view: null });
    await ended(call, "2026-06-21T10:00");
  });

  it("au clavier : six flèches font un seul geste, fini au bout d'un silence ou en sortant", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { container, call } = bar({ sun: "2026-06-21T08:00:00" });
      const slider = container.querySelector("[data-sun-time]");
      const six = async (from) => {
        for (let i = 1; i <= 6; i += 1) {
          await fireEvent.input(slider, { target: { value: String(from + 5 * i) } });
          await fireEvent.change(slider);
        }
      };
      await six(480);
      expect(ends(call)).toBe(0);
      await vi.advanceTimersByTimeAsync(900);
      await ended(call, "2026-06-21T08:30");
      await six(510);
      await fireEvent.blur(slider);
      await ended(call, "2026-06-21T09:00");
      await vi.advanceTimersByTimeAsync(2000);
      expect(ends(call)).toBe(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("date tapée chiffre à chiffre : un geste, jamais l'an 0002", async () => {
    const { container, call } = bar({ sun: "2026-06-21T08:00:00" });
    const input = container.querySelector("[data-sun-date]");
    for (const day of ["2026-06-02", "2026-06-24", "2026-01-24", "2026-12-24", "0002-12-24", "0020-12-24", "0202-12-24", "2027-12-24"]) {
      await fireEvent.input(input, { target: { value: day } });
    }
    await fireEvent.blur(input);
    await ended(call, "2027-12-24T08:00");
    expect(ends(call)).toBe(1);
    expect(sent(call).some((s) => s?.startsWith("0"))).toBe(false);
  });

  it("soleil jamais réglé : la bande le dit, sans heure inventée ; un geste le règle", async () => {
    const { container, call } = bar({ sun: null });
    const [date, slider] = ["[data-sun-date]", "[data-sun-time]"].map((s) => container.querySelector(s));
    expect(date.value).toBe("");
    expect(container.querySelector("[data-sun-clock]").textContent).toBe("--:--");
    expect(slider.getAttribute("aria-valuetext")).toBe("views-3d-sun-unset");
    await fireEvent.input(date, { target: { value: "2026-06-21" } });
    expect(container.querySelector("[data-sun-clock]").textContent).toBe("12:00");
    await fireEvent.blur(date);
    await ended(call, "2026-06-21T12:00");
  });

  it("année à plus de quatre chiffres : ignorée", async () => {
    const { container, call } = bar({ sun: "2026-06-21T08:00:00" });
    const date = container.querySelector("[data-sun-date]");
    expect(date.max).toBe("2199-12-31");
    await fireEvent.input(date, { target: { value: "20260-06-21" } });
    expect(call).not.toHaveBeenCalled();
  });

  it("REQ-08 : lieu inconnu, un bouton mène au panneau Terrain", async () => {
    const locate = vi.fn();
    const { container } = bar({ located: false }, { locate });
    expect(container.querySelector("[data-sun-time]")).toBeNull();
    await fireEvent.click(container.querySelector("[data-sun-locate]"));
    expect(locate).toHaveBeenCalledOnce();
  });

  it("interrupteur Ombres", async () => {
    const { container, call } = bar({});
    await fireEvent.click(container.querySelector("[data-sun-shadows]"));
    expect(call).toHaveBeenCalledWith("view.3d.mode", { view_id: "3d", shadows: false });
  });
});

it("gestes continus : une demande à la fois, la dernière valeur gagne", async () => {
  const seen = [];
  let free;
  const send = latest((x) => (seen.push(x), new Promise((r) => (free = r))));
  send({ a: 1 });
  send({ a: 2 });
  const end = send({ a: 3, b: 1 });
  expect(seen).toEqual([{ a: 1 }]);
  free();
  await waitFor(() => expect(seen).toEqual([{ a: 1 }, { a: 3, b: 1 }]));
  free();
  await end;
});
