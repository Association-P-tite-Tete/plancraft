// S24.15 : panneau Terrain, piloté avec un moteur factice qui répond aux commandes du registre
// passées par ui_call.
import { describe, it, expect, beforeEach } from "vitest";
import { render, fireEvent, waitFor } from "@testing-library/svelte";
import SitePanel from "./panels/SitePanel.svelte";
import { setBackend } from "./lib/api.js";
import { appState } from "./fixtures.js";
import { FIRST_SUN, results, formatArea, northFromKey, northFromPointer, MAX_RESULTS } from "../../../shared/ui/site/site.js";
import panelsData from "../../../../data/ui/panels.json";
import { loader } from "../../../shared/ui/panels/registry.js";

const t = (key, params = {}) => (params.count === undefined ? key : `${key}:${params.count}`);

const parcel = {
  id: "P1",
  polygon: [[0, 0], [20000, 0], [20000, 37000], [0, 37000]],
  area_mm2: 740e6,
  perimeter_mm: 114000,
  area_m2: 740,
  perimeter_m: 114,
  source: { provider: "fr-cadastre", reference: "21617000BE0312", dataset: "PCI Express", vintage: "2026-06-01", imported_on: "2026-12-19", licence: "Licence Ouverte Etalab 2.0", contenance_m2: 740 },
};

const EMPTY_SITE = { parcel: null, north_deg: null, ground_ngf_m: null, level0_ngf_m: null, features: [], plans: [], location: null, timezone_manual: false, sun: null };

function engine({ site = {}, offline = false, candidates = 3, hold = false } = {}) {
  const calls = [];
  // Tâche longue : `running` une fois, puis le résultat ; `hold` la garde en cours.
  let task = null;
  let current = { ...EMPTY_SITE, ...site };
  return {
    calls,
    /** Autre projet ouvert, ou terrain modifié : ce que `site.get` rend ensuite. */
    setSite: (over) => (current = { ...EMPTY_SITE, ...over }),
    /** La tâche en cours peut finir. */
    release: () => (hold = false),
    listen: async () => () => {},
    call: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "ui_task_start") {
        task = args;
        return { state: "running", percent: 0, message: "" };
      }
      if (cmd === "ui_task_cancel") {
        task = null;
        return null;
      }
      if (cmd === "ui_task_status") {
        if (!task) return { state: "cancelled", error: { code: "cancelled", message: "Annulé" } };
        if (hold) return { state: "running", command: task.command, percent: 35, message: "Lecture des bâtiments existants…" };
        try {
          return { state: "done", percent: 100, output: await answer(task.command, task.args) };
        } catch (error) {
          return { state: "failed", error };
        }
      }
      return cmd === "ui_call" ? answer(args.command, args.args) : null;
    },
  };

  async function answer(command, a) {
    if (command === "site.get") return current;
    if (command === "cadastre.search") {
      if (offline) throw { code: "cadastre_unreachable", message: "Cadastre injoignable" };
      return { parcels: Array.from({ length: candidates }, (_, i) => ({ id: `21617000BE03${10 + i}`, section: "BE", number: `03${10 + i}`, address: "1 Place de la Mairie", city: "Talant", area_m2: 740 + i, distance_m: i })) };
    }
    if (command === "site.parcel.import_cadastre") {
      if (offline) throw { code: "cadastre_unreachable", message: "Cadastre injoignable" };
      current = { ...current, parcel };
      return { parcel_id: "P1", area_mm2: 740e6, buildings: 0, north_deg: 359, source: parcel.source, geo: null };
    }
    if (command === "site.set_location") {
      if (Math.abs(a.lat) > 90) throw { code: "invalid_location", message: "Position invalide" };
      return { lat: a.lat, lon: a.lon, timezone: a.timezone ?? "Etc/UTC" };
    }
    if (command === "site.set_north") return { angle_deg: a.angle_deg };
    if (command === "site.set_altitude") return { ground_ngf_m: a.ground_ngf_m, level0_ngf_m: null };
    if (command === "siteplan.create") return { view_id: "V1", scale: 200 };
    if (command === "siteplan.setback_dims") return { dimensions: [{}, {}, {}] };
    if (command === "sun.set") return { datetime: a.datetime, azimuth_deg: 180, elevation_deg: 60, plan_bearing_deg: 180, warnings: [] };
    if (command === "sun.study") return { images: ["a.png", "b.png"] };
    return {};
  }
}

/** Entrées passées à `command` : appels directs et tâches. */
function ui(calls, command) {
  return calls.filter(([c, a]) => (c === "ui_call" || c === "ui_task_start") && a.command === command).map(([, a]) => a.args);
}

let backend;
let ran;
const run = async (p) => {
  ran.push(p);
  await p;
};

function mount(over = {}) {
  return render(SitePanel, { state: appState(over), t, run });
}

beforeEach(() => {
  ran = [];
});

describe("panneau Terrain (S24.15)", () => {
  it("déclaré dans data/ui/panels.json avec son composant", () => {
    const p = panelsData.panels.find((x) => x.id === "site");
    expect(p).toMatchObject({ component: "site", icon: "metier-terrain", mode: "simple", refresh: ["site.get"] });
    expect(loader("site")).toBeTypeOf("function");
  });

  it("REQ-01 : la recherche ne part qu'au clic et montre au plus 10 résultats", async () => {
    setBackend((backend = engine({ candidates: 14 })));
    const { container } = mount();
    await waitFor(() => expect(ui(backend.calls, "site.get").length).toBeGreaterThan(0));
    await fireEvent.input(container.querySelector("[data-site-query]"), { target: { value: "1 Place de la Mairie Talant" } });
    expect(ui(backend.calls, "cadastre.search")).toHaveLength(0);
    await fireEvent.click(container.querySelector("[data-site-search]"));
    await waitFor(() => expect(container.querySelectorAll("[data-site-result]")).toHaveLength(MAX_RESULTS));
    expect(ui(backend.calls, "cadastre.search")[0]).toEqual({ query: "1 Place de la Mairie Talant" });
  });

  it("REQ-02, REQ-04 : choisir une parcelle l'importe, puis référence, surface et millésime", async () => {
    setBackend((backend = engine()));
    const { container, rerender } = mount();
    await fireEvent.input(container.querySelector("[data-site-query]"), { target: { value: "Talant" } });
    await fireEvent.click(container.querySelector("[data-site-search]"));
    await waitFor(() => expect(container.querySelector("[data-site-result]")).toBeTruthy());
    await fireEvent.click(container.querySelector("[data-site-result='21617000BE0310']"));
    await waitFor(() => expect(ui(backend.calls, "site.parcel.import_cadastre")).toHaveLength(1));
    expect(ui(backend.calls, "site.parcel.import_cadastre")[0]).toEqual({ parcel_id: "21617000BE0310", buildings: true });
    await waitFor(() => expect(container.querySelector("[data-site-task]")).toBeNull());
    // Le projet a changé : l'état de l'application se rafraîchit, le panneau relit le terrain.
    await rerender({ state: appState({ status: { ...appState().status, history_len: 5, history_applied: 5 } }), t, run });
    await waitFor(() => expect(container.querySelector("[data-site-reference]")?.textContent).toBe("21617000BE0312"));
    expect(container.querySelector("[data-site-area]").textContent).toBe("740 m²");
    expect(container.querySelector("[data-site-vintage]").textContent).toBe("2026-06-01");
  });

  it("REQ-03 : cadastre hors ligne, message et saisie manuelle du contour", async () => {
    setBackend((backend = engine({ offline: true })));
    const { container } = mount();
    await fireEvent.input(container.querySelector("[data-site-query]"), { target: { value: "Talant" } });
    await fireEvent.click(container.querySelector("[data-site-search]"));
    await waitFor(() => expect(container.querySelector("[data-site-offline]")).toBeTruthy());
    expect(container.querySelector("[data-site-offline]").textContent).toContain("site-panel-offline");
    await fireEvent.click(container.querySelector("[data-site-manual]"));
    expect(backend.calls).toContainEqual(["ui_set_tool", { name: "site-parcel" }]);
  });

  it("REQ-05, REQ-06 : nord en degrés, altitude en mètres NGF", async () => {
    setBackend((backend = engine({ site: { parcel } })));
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-site-parcel]")).toBeTruthy());
    const north = container.querySelector("[data-site-north]");
    north.value = "12.5";
    await fireEvent.change(north);
    await waitFor(() => expect(ui(backend.calls, "site.set_north")).toEqual([{ angle_deg: 12.5 }]));
    const alt = container.querySelector("[data-site-altitude]");
    await fireEvent.input(alt, { target: { value: "251.4" } });
    await fireEvent.change(alt);
    await waitFor(() => expect(ui(backend.calls, "site.set_altitude")).toEqual([{ ground_ngf_m: 251.4 }]));
  });

  it("REQ-05 : la flèche du nord tourne au pointeur", () => {
    const rect = { left: 0, top: 0, width: 40, height: 40 };
    expect(northFromPointer(rect, 20, 0)).toBe(0);
    expect(northFromPointer(rect, 40, 20)).toBe(90);
    expect(northFromPointer(rect, 0, 20)).toBe(270);
  });

  it("REQ-07, REQ-08 : plan de masse puis retraits sur ce plan", async () => {
    setBackend((backend = engine({ site: { parcel } })));
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-site-plan]").disabled).toBe(false));
    await fireEvent.click(container.querySelector("[data-site-plan]"));
    await waitFor(() => expect(container.querySelector("[data-site-plan-created]")).toBeTruthy());
    await waitFor(() => expect(ui(backend.calls, "ui.views.open")).toEqual([{ view: { kind: "site_plan", id: "V1" } }]));
    await fireEvent.click(container.querySelector("[data-site-setbacks]"));
    await waitFor(() => expect(ui(backend.calls, "siteplan.setback_dims")).toEqual([{ view_id: "V1" }]));
  });

  it("REQ-10, REQ-11 : date et heure du soleil, étude d'ensoleillement", async () => {
    setBackend((backend = engine({ site: { parcel, location: { lat: 47.3, lon: 5, timezone: "Europe/Paris" } } })));
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-site-lat]").value).toBe("47.3"));
    const [date, time] = ["date", "time"].map((k) => container.querySelector(`[data-site-${k}]`));
    // Pas encore réglé : rien n'est montré comme un réglage, l'étude attend une date.
    expect([date.value, time.value]).toEqual(["", ""]);
    expect(container.querySelector("[data-site-sun-unset]").textContent).toBe("views-3d-sun-unset");
    await fireEvent.input(container.querySelector("[data-site-dir]"), { target: { value: "/tmp/soleil" } });
    expect(container.querySelector("[data-site-study]").disabled).toBe(true);
    await fireEvent.input(time, { target: { value: "15:30" } });
    await fireEvent.change(time);
    // L'heure seule : le jour est celui que propose la vue 3D.
    await waitFor(() => expect(ui(backend.calls, "sun.set")).toEqual([{ datetime: `${FIRST_SUN[0]}T15:30` }]));
    await fireEvent.click(container.querySelector("[data-site-study]"));
    await waitFor(() => expect(container.querySelector("[data-site-images]")?.textContent).toBe("site-panel-study-done:2"));
    expect(ui(backend.calls, "sun.study")[0]).toEqual({ date: FIRST_SUN[0], from: "08:00", to: "20:00", step_min: 60, dir: "/tmp/soleil" });
  });

  it("REQ-01 : adresse sans parcelle, dite sous la recherche", async () => {
    setBackend((backend = engine({ candidates: 0 })));
    const { container } = mount();
    await fireEvent.input(container.querySelector("[data-site-query]"), { target: { value: "Nulle part" } });
    await fireEvent.click(container.querySelector("[data-site-search]"));
    await waitFor(() => expect(container.textContent).toContain("site-panel-no-result"));
    expect(container.querySelector("[data-site-error]")).toBeNull();
  });

  it("REQ-02, REQ-11 : progression et annulation d'une tâche longue", async () => {
    setBackend((backend = engine({ hold: true, site: { parcel } })));
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-site-parcel]")).toBeTruthy());
    await fireEvent.input(container.querySelector("[data-site-dir]"), { target: { value: "/tmp/soleil" } });
    await fireEvent.click(container.querySelector("[data-site-study]"));
    await waitFor(() => expect(container.querySelector("[data-site-task='sun.study'] progress")?.value).toBe(35));
    expect(container.querySelector("[data-site-task]").textContent).toContain("Lecture des bâtiments");
    // Une seule tâche à la fois : la recherche attend.
    expect(container.querySelector("[data-site-search]").disabled).toBe(true);
    await fireEvent.click(container.querySelector("[data-site-cancel]"));
    await waitFor(() => expect(container.querySelector("[data-site-cancelled]")).toBeTruthy());
    expect(container.querySelector("[data-site-task]")).toBeNull();
    expect(container.querySelector("[data-site-images]")).toBeNull();
    expect(container.querySelector("[data-site-error]")).toBeNull();
  });

  it("REQ-05 : la flèche du nord tourne au clavier, un seul enregistrement au relâchement", async () => {
    setBackend((backend = engine({ site: { parcel, north_deg: 359 } })));
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-site-north]").value).toBe("359"));
    const compass = container.querySelector("[data-site-compass]");
    for (let i = 0; i < 3; i++) await fireEvent.keyDown(compass, { key: "ArrowRight" });
    expect(ui(backend.calls, "site.set_north")).toHaveLength(0);
    await fireEvent.keyUp(compass, { key: "ArrowRight" });
    await waitFor(() => expect(ui(backend.calls, "site.set_north")).toEqual([{ angle_deg: 2 }]));
    expect(northFromKey(5, "PageDown")).toBe(350);
    expect(northFromKey(5, "Home")).toBe(0);
    expect(northFromKey(5, "a")).toBeNull();
  });

  it("navigateur : pas d'étude d'ensoleillement, le rendu 3D n'y existe pas", async () => {
    setBackend((backend = engine({ site: { parcel } })));
    const { container } = mount({ views: { tabs: [], plan_only: true } });
    await waitFor(() => expect(container.querySelector("[data-site-parcel]")).toBeTruthy());
    expect(container.querySelector("[data-site-study]")).toBeNull();
    expect(container.querySelector("[data-site-date]")).toBeTruthy();
  });

  it("REQ-12 : sans parcelle, Plan de masse et Retraits désactivés avec une infobulle", async () => {
    setBackend((backend = engine()));
    const { container } = mount();
    await waitFor(() => expect(ui(backend.calls, "site.get").length).toBeGreaterThan(0));
    for (const sel of ["[data-site-plan]", "[data-site-setbacks]"]) {
      const b = container.querySelector(sel);
      expect(b.disabled).toBe(true);
      expect(b.title).toBe("site-panel-needs-parcel");
    }
  });

  /** État de l'application sur le document `doc`. */
  const onDoc = (doc, history = 4) => ({ state: appState({ status: { ...appState().status, doc, history_len: history, history_applied: history } }), t, run });

  it("changer de projet efface position, plan et retraits du précédent", async () => {
    setBackend((backend = engine({ site: { parcel, location: { lat: 47.3, lon: 5, timezone: "Europe/Paris" }, sun: { datetime: "2026-12-21T09:30:00" } } })));
    const { container, rerender } = render(SitePanel, onDoc("doc-1"));
    await waitFor(() => expect(container.querySelector("[data-site-lon]").value).toBe("5"));
    expect(container.querySelector("[data-site-date]").value).toBe("2026-12-21");
    await fireEvent.click(container.querySelector("[data-site-plan]"));
    await waitFor(() => expect(container.querySelector("[data-site-plan-created]")).toBeTruthy());
    // Même nom, même nombre d'opérations : seul le document change.
    backend.setSite({ parcel });
    await rerender(onDoc("doc-2"));
    await waitFor(() => expect(container.querySelector("[data-site-lon]").value).toBe(""));
    expect(container.querySelector("[data-site-date]").value).toBe("");
    expect(container.querySelector("[data-site-plan-created]")).toBeNull();
    expect(container.querySelector("[data-site-setbacks]").disabled).toBe(true);
    // La latitude seule ne part pas avec la longitude de l'autre projet.
    const lat = container.querySelector("[data-site-lat]");
    await fireEvent.input(lat, { target: { value: "43.6" } });
    await fireEvent.change(lat);
    expect(ui(backend.calls, "site.set_location")).toHaveLength(0);
  });

  it("saisie en cours gardée au survol du plan et pendant une autre modification", async () => {
    setBackend((backend = engine({ site: { parcel } })));
    const { container, rerender } = render(SitePanel, onDoc("doc-1"));
    await waitFor(() => expect(container.querySelector("[data-site-parcel]")).toBeTruthy());
    const [lat, lon] = ["lat", "lon"].map((k) => container.querySelector(`[data-site-${k}]`));
    await fireEvent.input(lat, { target: { value: "43.6" } });
    await fireEvent.change(lat);
    // Survol : l'état est renouvelé, le projet n'a pas changé, le terrain n'est pas relu.
    const reads = ui(backend.calls, "site.get").length;
    const hover = onDoc("doc-1");
    hover.state.status.cursor = [1200, 300];
    await rerender(hover);
    await new Promise((r) => setTimeout(r, 20));
    expect(ui(backend.calls, "site.get")).toHaveLength(reads);
    expect(lat.value).toBe("43.6");
    // Autre modification du projet : le terrain est relu, la position n'a pas changé.
    await rerender(onDoc("doc-1", 5));
    await waitFor(() => expect(ui(backend.calls, "site.get").length).toBeGreaterThan(reads));
    await new Promise((r) => setTimeout(r, 20));
    expect(lat.value).toBe("43.6");
    await fireEvent.input(lon, { target: { value: "1.44" } });
    await fireEvent.change(lon);
    await waitFor(() => expect(ui(backend.calls, "site.set_location")).toEqual([{ lat: 43.6, lon: 1.44 }]));
  });

  it("REQ-10 : vider latitude ou longitude rend la valeur enregistrée, sans l'écrire à 0", async () => {
    setBackend((backend = engine({ site: { location: { lat: 60, lon: 6, timezone: "Etc/UTC" } } })));
    const { container } = mount();
    for (const [key, value] of [["lat", "60"], ["lon", "6"]]) {
      const field = container.querySelector(`[data-site-${key}]`);
      await waitFor(() => expect(field.value).toBe(value));
      await fireEvent.input(field, { target: { value: "" } });
      await fireEvent.change(field);
      await waitFor(() => expect(field.value).toBe(value));
    }
    expect(ui(backend.calls, "site.set_location")).toHaveLength(0);
  });

  it("REQ-10 : latitude refusée puis vidée ou retapée, le message d'erreur disparaît", async () => {
    setBackend((backend = engine({ site: { location: { lat: 60, lon: 6, timezone: "Etc/UTC" } } })));
    const { container } = mount();
    const lat = container.querySelector("[data-site-lat]");
    await waitFor(() => expect(lat.value).toBe("60"));
    for (const fixed of ["", "60"]) {
      await fireEvent.input(lat, { target: { value: "95" } });
      await fireEvent.change(lat);
      await waitFor(() => expect(container.querySelector("[data-site-error]")).toBeTruthy());
      await fireEvent.input(lat, { target: { value: fixed } });
      await fireEvent.change(lat);
      await waitFor(() => expect(container.querySelector("[data-site-error]")).toBeNull());
      expect(lat.value).toBe("60");
    }
  });

  it("projet sans position : un champ vidé reste vide, rien n'est écrit", async () => {
    setBackend((backend = engine()));
    const { container } = mount();
    await waitFor(() => expect(ui(backend.calls, "site.get").length).toBeGreaterThan(0));
    const [lat, lon] = ["lat", "lon"].map((k) => container.querySelector(`[data-site-${k}]`));
    await fireEvent.input(lon, { target: { value: "6" } });
    await fireEvent.input(lat, { target: { value: "60" } });
    await fireEvent.input(lat, { target: { value: "" } });
    await fireEvent.change(lat);
    expect(lat.value).toBe("");
    expect(ui(backend.calls, "site.set_location")).toHaveLength(0);
  });

  it("REQ-10 : date du soleil annulée, les champs redeviennent vides", async () => {
    setBackend((backend = engine({ site: { sun: { datetime: "2026-12-21T09:30:00" } } })));
    const { container, rerender } = render(SitePanel, onDoc("doc-1", 5));
    await waitFor(() => expect(container.querySelector("[data-site-date]").value).toBe("2026-12-21"));
    backend.setSite({});
    await rerender(onDoc("doc-1", 4));
    await waitFor(() => expect(container.querySelector("[data-site-date]").value).toBe(""));
    expect(container.querySelector("[data-site-time]").value).toBe("");
    // La date seule : l'heure est midi.
    const date = container.querySelector("[data-site-date]");
    // Date hors bornes quittée : le champ revient à la valeur du projet, ici aucune.
    await fireEvent.input(date, { target: { value: "1850-03-01" } });
    await fireEvent.change(date);
    await fireEvent.blur(date);
    await waitFor(() => expect(date.value).toBe(""));
    // Année tapée chiffre à chiffre : une seule écriture, la bonne.
    for (const value of ["0002-03-01", "0020-03-01", "0202-03-01"]) {
      await fireEvent.input(date, { target: { value } });
      await fireEvent.change(date);
    }
    await fireEvent.input(date, { target: { value: "2026-03-01" } });
    await fireEvent.change(date);
    await waitFor(() => expect(ui(backend.calls, "sun.set")).toEqual([{ datetime: "2026-03-01T12:00" }]));
  });

  it("étude de l'ancien projet : son résultat n'apparaît pas dans le nouveau", async () => {
    setBackend((backend = engine({ hold: true, site: { parcel } })));
    const { container, rerender } = render(SitePanel, onDoc("doc-1"));
    await fireEvent.input(container.querySelector("[data-site-dir]"), { target: { value: "/tmp/soleil" } });
    await fireEvent.click(container.querySelector("[data-site-study]"));
    await waitFor(() => expect(container.querySelector("[data-site-task]")).toBeTruthy());
    await rerender(onDoc("doc-2"));
    backend.release();
    await waitFor(() => expect(container.querySelector("[data-site-task]")).toBeNull());
    // Le résultat s'afficherait juste après la fin de la tâche.
    await new Promise((r) => setTimeout(r, 20));
    expect(container.querySelector("[data-site-images]")).toBeNull();
    expect(container.querySelector("[data-site-error]")).toBeNull();
  });

  it("recherche de l'ancien projet : résultats absents du nouveau", async () => {
    setBackend((backend = engine({ hold: true })));
    const { container, rerender } = render(SitePanel, onDoc("doc-1"));
    await fireEvent.input(container.querySelector("[data-site-query]"), { target: { value: "Talant" } });
    await fireEvent.click(container.querySelector("[data-site-search]"));
    await waitFor(() => expect(container.querySelector("[data-site-task]")).toBeTruthy());
    await rerender(onDoc("doc-2"));
    backend.release();
    await waitFor(() => expect(container.querySelector("[data-site-task]")).toBeNull());
    // Le résultat s'afficherait juste après la fin de la tâche.
    await new Promise((r) => setTimeout(r, 20));
    expect(container.querySelector("[data-site-results]")).toBeNull();
  });

  it("plan de masse annulé : ni « créé », ni retraits à coter", async () => {
    setBackend((backend = engine({ site: { parcel } })));
    const { container, rerender } = render(SitePanel, onDoc("doc-1"));
    await waitFor(() => expect(container.querySelector("[data-site-plan]").disabled).toBe(false));
    await fireEvent.click(container.querySelector("[data-site-plan]"));
    await waitFor(() => expect(container.querySelector("[data-site-plan-created]")).toBeTruthy());
    backend.setSite({ parcel, plans: [{ id: "V1", name: "Plan de masse" }] });
    await rerender(onDoc("doc-1", 5));
    await waitFor(() => expect(container.querySelector("[data-site-plan-open]")).toBeTruthy());
    expect(container.querySelector("[data-site-plan-created]")).toBeTruthy();
    backend.setSite({ parcel });
    await rerender(onDoc("doc-1", 6));
    await waitFor(() => expect(container.querySelector("[data-site-plan-created]")).toBeNull());
    expect(container.querySelector("[data-site-setbacks]").disabled).toBe(true);
  });

  it("REQ-05 : vider le champ du nord ne l'enregistre pas à 0", async () => {
    setBackend((backend = engine({ site: { parcel, north_deg: 12 } })));
    const { container } = mount();
    const north = () => container.querySelector("[data-site-north]");
    await waitFor(() => expect(north().value).toBe("12"));
    north().value = "";
    await fireEvent.change(north());
    expect(north().value).toBe("12");
    expect(ui(backend.calls, "site.set_north")).toHaveLength(0);
  });

  it("REQ-10 : corriger la position garde un fuseau choisi à la main", async () => {
    const location = { lat: 52.5, lon: 13.4, timezone: "Europe/Berlin" };
    setBackend((backend = engine({ site: { location, timezone_manual: true } })));
    const { container } = mount();
    const lat = container.querySelector("[data-site-lat]");
    await waitFor(() => expect(lat.value).toBe("52.5"));
    await fireEvent.input(lat, { target: { value: "52.4" } });
    await fireEvent.change(lat);
    await waitFor(() => expect(ui(backend.calls, "site.set_location")).toEqual([{ lat: 52.4, lon: 13.4, timezone: "Europe/Berlin" }]));
  });

  it("REQ-02 : panneau fermé puis rouvert pendant une recherche, progression et résultat reviennent", async () => {
    setBackend((backend = engine({ hold: true })));
    const first = mount();
    await fireEvent.input(first.container.querySelector("[data-site-query]"), { target: { value: "Talant" } });
    await fireEvent.click(first.container.querySelector("[data-site-search]"));
    await waitFor(() => expect(first.container.querySelector("[data-site-task]")).toBeTruthy());
    first.unmount();
    const { container } = mount();
    await waitFor(() => expect(container.querySelector("[data-site-task='cadastre.search'] progress")?.value).toBe(35));
    expect(container.querySelector("[data-site-cancel]")).toBeTruthy();
    backend.release();
    await waitFor(() => expect(container.querySelectorAll("[data-site-result]")).toHaveLength(3));
    expect(container.querySelector("[data-site-task]")).toBeNull();
  });

  it("aides : résultats limités, surface à la française", () => {
    expect(results({ parcels: Array.from({ length: 12 }, (_, i) => ({ id: i })) })).toHaveLength(10);
    expect(results(null)).toEqual([]);
    expect(formatArea(740.4)).toBe("740");
    expect(formatArea(12.345)).toBe("12,35");
  });
});
