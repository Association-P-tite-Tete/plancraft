// S25.5 : captures du guide utilisateur (REQ-03, REQ-04), une par page et par langue, produites
// par l'application navigateur et jamais à la main. Projet Playwright `captures` :
// `npx playwright test --project=captures` écrit site/public/guide/captures/<langue>/<page>.png.
// Chaque page a sa scène : la maison d'exemple se complète d'une page à l'autre et le panneau, la
// palette ou le dialogue dont parle la page est ouvert. La CI refuse ensuite deux pages d'une
// langue avec la même image (scripts/ci/same_png.py --distinct).
import { test, expect } from "@playwright/test";
import { readFileSync, mkdirSync } from "node:fs";
import { planFrame } from "./helpers/plan.js";

const OUT = new URL("../../../site/public/guide/captures/", import.meta.url);
const PAGES = readFileSync(new URL("../../../docs/user/sommaire.yaml", import.meta.url), "utf8")
  .split("\n")
  .map((l) => /^\s*-\s*([a-z0-9_-]+)\s*$/.exec(l)?.[1])
  .filter(Boolean);
// Captures en plus de celle de la page (`<page>-<sujet>`), pour un panneau ou un onglet à part.
const EXTRAS = ["pieces-tantiemes", "pieces-materiaux", "conformite-decence", "export-imprimer"];
const LANGS = { fr: "fr-FR", en: "en-US" };
// Libellé de l'outil Mur dans chaque langue, et celui de l'autre langue qui ne doit pas paraître.
const WALL = { fr: ["Mur", "Wall"], en: ["Wall", "Mur"] };
// Textes saisis dans le projet d'exemple.
const TEXTS = {
  fr: {
    living: "Séjour", bedroom: "Chambre", bathroom: "Salle de bain",
    floor: "Étage", room: /^Pièce \d$/, oak: "Parquet chêne clair",
    sheet: "Plan du rez-de-chaussée", proposal: "Ajouter une fenêtre à la chambre",
    remark: "Agrandir cette fenêtre ?",
  },
  en: {
    living: "Living room", bedroom: "Bedroom", bathroom: "Bathroom",
    floor: "First floor", room: /^Room \d$/, oak: "Light oak parquet",
    sheet: "Ground floor plan", proposal: "Add a window to the bedroom",
    remark: "Make this window larger?",
  },
};

/** Commande du registre par l'interface, panneaux rafraîchis ; une erreur fait échouer l'essai. */
const ui = (page, command, args = {}) =>
  page.evaluate(([c, a]) => window.plancraft.backend.call("ui_call", { command: c, args: a }), [command, args]);
const action = (page, name) => page.evaluate((n) => window.plancraft.backend.call("ui_action", { name: n }), name);
const trade = (page, id) => page.locator(`[data-trade=${id}]`).click();
/** Panneaux ouverts, tous les autres fermés. */
const panels = (page, right) => ui(page, "ui.layout.set", { slots: { left: [], right, bottom: [] } });

/** Sélectionne l'objet dessiné sous un point du projet (mm), plan cadré. */
async function select(page, point) {
  await action(page, "fit");
  await page.locator("[data-tool=select]").first().click();
  await page.mouse.click(...(await planFrame(page)).at(point));
  await expect.poll(() => page.evaluate(() => window.plancraft.backend.raw("ui_state").selection_count)).toBe(1);
}

/**
 * Projet neuf dans la langue de la page (REQ-04) : vues, pièces, matériaux et cartouche prennent
 * leurs noms dans la langue du projet, choisie par le pays à la création. Les règles restent celles
 * de la France, dont parlent les pages.
 */
async function newProject(page, lang) {
  if (lang === "fr") return page.locator("[data-file=new]").click();
  await page.evaluate(() => window.plancraft.backend.call("ui_create_project", { answers: { name: "New project", country: "GB" } }));
  await ui(page, "project.set_locale", { jurisdiction: "FR", doc_language: "en", locale: "en" });
  // Le premier niveau s'appelle « RDC » dans toutes les langues.
  const level_id = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels.active);
  await ui(page, "level.update", { level_id, name: "Ground floor" });
}

/** Dépose un fichier dans la fenêtre, comme depuis le bureau de l'utilisateur. */
async function dropFile(page, url) {
  const data = await page.evaluateHandle(([name, b64]) => {
    const transfer = new DataTransfer();
    transfer.items.add(new File([Uint8Array.from(atob(b64), (ch) => ch.charCodeAt(0))], name));
    return transfer;
  }, [url.pathname.split("/").pop(), readFileSync(url).toString("base64")]);
  for (const type of ["dragenter", "dragover", "drop"]) await page.dispatchEvent(".web", type, { dataTransfer: data });
  await expect.poll(() => page.evaluate(() => window.plancraft.backend.call("ui_call", { command: "history.list" }).then((h) => h.ops.some((o) => o.command === "import.dxf")))).toBe(true);
}

const deselect = (page) => ui(page, "selection.set", { object_ids: [] });

/** Éloigne la vue à la molette, autour de son centre. */
async function wheelOut(page, delta) {
  const { x, y, width, height } = await page.locator("canvas").first().boundingBox();
  await page.mouse.move(x + width / 2, y + height / 2);
  await page.mouse.wheel(0, delta);
}

/** Annule les `n` dernières commandes : objets utiles à une seule capture. */
async function undo(page, n) {
  for (let i = 0; i < n; i++) await action(page, "undo");
}

/** Une scène par capture du guide (mode avancé, celui d'un premier démarrage), jouées dans cet ordre sur le même projet (`c` : ids et textes). */
const SCENES = {
  // Les deux premières scènes ont leur propre dessin, annulé avant la maison d'exemple.
  async importer(page, c) {
    c.level = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels.active);
    await dropFile(page, new URL("../../../tests/corpus/dxf/plancraft-maison-plain-pied-r2013.dxf", import.meta.url));
    await trade(page, "structure");
    await panels(page, ["inspector"]);
    await action(page, "fit");
  },
  async premierplan(page, c) {
    await undo(page, 1);
    const wall = (points, thickness, closed = false) =>
      ui(page, "wall.create", { level_id: c.level, points, closed, thickness });
    const outer = (await wall([[0, 5000], [8000, 5000], [8000, 0], [0, 0]], 200, true)).wall_ids;
    const partition = (await wall([[4800, 5000], [4800, 0]], 100)).wall_ids[0];
    await ui(page, "door.place", { wall_id: partition, offset: 2100, width: 830, height: 2150, kind: "swing" });
    await ui(page, "window.place", { wall_id: outer[0], offset: 1500, width: 1400, height: 1350, sill: 900, kind: "double" });
    const { rooms } = await ui(page, "room.list", { level_id: c.level });
    const x = (r) => Math.min(...r.polygon.map(([px]) => px));
    const [left, right] = [...rooms].sort((a, b) => x(a) - x(b));
    await ui(page, "room.update", { room_id: left.room_id, name: c.text.living, usage: "living" });
    await ui(page, "room.update", { room_id: right.room_id, name: c.text.bedroom, usage: "bedroom" });
    await action(page, "fit");
    await select(page, [1500, 2500]);
  },
  async murs(page, c) {
    await deselect(page);
    await undo(page, 6);
    const wall = (points, thickness, closed = false) =>
      ui(page, "wall.create", { level_id: c.level, points, closed, thickness });
    c.walls = (await wall([[0, 0], [9000, 0], [9000, 7000], [0, 7000]], 200, true)).wall_ids;
    c.partition = (await wall([[5000, 0], [5000, 7000]], 100)).wall_ids[0];
    c.partition2 = (await wall([[5000, 4200], [9000, 4200]], 100)).wall_ids[0];
    await trade(page, "structure");
    await panels(page, ["inspector"]);
    await select(page, [2500, 0]);
    // Noms donnés aux pièces détectées : langue du projet.
    const { rooms } = await ui(page, "room.list", { level_id: c.level });
    for (const r of rooms) expect(r.name).toMatch(c.text.room);
  },
  async ouvertures(page, c) {
    const win = (wall_id, offset, width, height, sill) =>
      ui(page, "window.place", { wall_id, offset, width, height, sill, kind: "double" });
    const door = (wall_id, offset, width, more = {}) =>
      ui(page, "door.place", { wall_id, offset, width, height: 2150, kind: "swing", ...more });
    await door(c.walls[3], 800, 900);
    await win(c.walls[0], 1500, 1800, 1350, 900);
    c.window = (await win(c.walls[0], 6200, 1200, 1350, 900)).opening_id;
    await win(c.walls[2], 1200, 600, 750, 1350);
    await door(c.partition, 2600, 830);
    await door(c.partition, 5400, 830);
    await trade(page, "openings");
    await select(page, [2400, 0]);
  },
  async pieces(page, c) {
    await deselect(page);
    const { rooms } = await ui(page, "room.list", { level_id: c.level });
    // De la plus grande à la plus petite : séjour, chambre, salle de bain.
    const area = ({ polygon: p }) =>
      Math.abs(p.reduce((sum, [x, y], i) => sum + x * p[(i + 1) % p.length][1] - y * p[(i + 1) % p.length][0], 0));
    const byArea = [...rooms].sort((a, b) => area(b) - area(a));
    const uses = [["living", "living"], ["bedroom", "bedroom"], ["bathroom", "bathroom"]];
    for (const [i, [name, usage]] of uses.entries())
      await ui(page, "room.update", { room_id: byArea[i].room_id, name: c.text[name], usage });
    c.rooms = byArea.map((r) => r.room_id);
    await trade(page, "rooms");
    await panels(page, ["rooms"]);
    await expect(page.locator("[data-room]")).toHaveCount(3);
    await action(page, "fit");
  },
  async "pieces-tantiemes"(page, c) {
    // Deux lots le temps de la capture.
    for (const [number, room_ids] of [["1", [c.rooms[0]]], ["2", c.rooms.slice(1)]]) {
      const { lot_id } = await ui(page, "lot.create", { number, kind: "dwelling" });
      await ui(page, "lot.assign_rooms", { lot_id, room_ids });
    }
    await page.locator("[data-rooms-tab=shares]").click();
    await expect(page.locator("[data-shares-lot]")).toHaveCount(2);
    await expect(page.locator("[data-shares-total]")).toHaveText("1000");
  },
  async "pieces-materiaux"(page, c) {
    await undo(page, 4);
    await ui(page, "material.apply", { material_id: "oak_parquet", target: { kind: "face", id: c.rooms[0], face: "floor" } });
    await panels(page, ["materials"]);
    await expect(page.locator("[data-material=oak_parquet] [data-area]")).toBeVisible();
    // Noms des matériaux : langue du projet, pas celle de l'interface.
    await expect(page.locator("[data-material=oak_parquet] .name")).toHaveText(c.text.oak);
    await page.locator("[data-material=oak_parquet] button").first().click();
    await action(page, "fit");
  },
  async cotes(page) {
    await page.locator("[data-tool=select]").first().click();
    await undo(page, 1);
    await ui(page, "dimension.auto", { view_id: "plan" });
    await trade(page, "dimensions");
    await panels(page, ["inspector"]);
    await action(page, "fit");
  },
  async niveaux(page, c) {
    // Les cotes ne servent qu'à la page précédente : le plan reste lisible sur les suivantes.
    await action(page, "undo");
    const upper = await ui(page, "level.create", { name: c.text.floor, kind: "storey", storey_height: 2700, floor_thickness: 200 });
    c.upper = upper.level_id;
    await trade(page, "structure");
    await panels(page, ["levels"]);
    await action(page, "fit");
  },
  async structure(page, c) {
    const { stair_id } = await ui(page, "stair.create", {
      from_level_id: c.level, to_level_id: c.upper, shape: "straight", origin: [700, 1900], direction_deg: 0, width: 900,
    });
    await panels(page, ["inspector"]);
    await ui(page, "selection.set", { object_ids: [stair_id] });
    await action(page, "fit");
  },
  async toiture(page, c) {
    await undo(page, 1);
    const { roof_id } = await ui(page, "roof.generate", { level_id: c.level, shape: "gable", pitch_deg: 35 });
    await ui(page, "selection.set", { object_ids: [roof_id] });
    await action(page, "fit");
  },
  async vues(page, c) {
    await deselect(page);
    await undo(page, 1);
    await ui(page, "section.create", { level_id: c.level, line: [[-800, 2400], [9800, 2400]], look: "left" });
    await trade(page, "dimensions");
    await action(page, "fit");
    // Vue élargie aux flèches du trait de coupe.
    await wheelOut(page, 100);
  },
  async renovation(page, c) {
    await undo(page, 1);
    await ui(page, "phase.set", { object_ids: [...c.walls, c.partition, c.partition2], created: "existing" });
    await ui(page, "phase.demolish", { object_ids: [c.partition2] });
    await ui(page, "defect.add", { level_id: c.level, position: [0, 3600], kind: "crack", severity: 2, wall_id: c.walls[3] });
    await ui(page, "defect.add", { level_id: c.level, position: [6000, 6900], kind: "damp", severity: 3, wall_id: c.walls[2] });
    await trade(page, "structure");
    await panels(page, ["defects"]);
    await ui(page, "phase.view", { view_id: "plan", phase: "overlay" });
    await action(page, "fit");
  },
  async dossier(page) {
    await undo(page, 5);
    for (const [type, date] of [["dpe", "2025-06-01"], ["asbestos", "2025-06-01"], ["electrical", "2025-06-01"]])
      await ui(page, "diagnostic.add", { type, date, usage: "sale" });
    await trade(page, "rooms");
    await panels(page, ["diagnostics"]);
    await action(page, "fit");
  },
  async bibliotheque(page, c) {
    await undo(page, 3);
    const put = (item_id, point, rotation_deg = 0) => ui(page, "library.place", { level_id: c.level, item_id, point, rotation_deg });
    await put("sofa-3", [650, 3200], 90);
    await put("coffee-table", [1900, 3200], 90);
    await put("dining-table-6", [2600, 5700]);
    await put("bed-queen", [7850, 2300], 90);
    await trade(page, "structure");
    await panels(page, ["library"]);
    await action(page, "fit");
  },
  async electricite(page, c) {
    await undo(page, 4);

    const put = (kind, point) => ui(page, "elec.place", { level_id: c.level, kind, point });
    const sockets = [];
    for (const p of [[150, 3200], [4850, 1000], [5150, 1000], [8850, 2500]]) sockets.push((await put("socket", p)).device_id);
    const lamp = await put("ceiling_light", [2500, 3500]);
    const control = await put("switch", [150, 5000]);
    await ui(page, "elec.link", { control_id: control.device_id, target_ids: [lamp.device_id] });
    const lamp2 = await put("ceiling_light", [7000, 2100]);
    const control2 = await put("switch", [5150, 3700]);
    await ui(page, "elec.link", { control_id: control2.device_id, target_ids: [lamp2.device_id] });
    const board = await ui(page, "elec.panel.create", { level_id: c.level, point: [150, 6500] });
    const circuit = async (usage, device_ids) => {
      const { circuit_id } = await ui(page, "elec.circuit.create", { panel_id: board.panel_id, usage });
      await ui(page, "elec.circuit.assign", { circuit_id, device_ids });
    };
    await circuit("lighting", [lamp.device_id, lamp2.device_id]);
    await circuit("sockets", sockets);
    await trade(page, "electricity");
    await panels(page, ["elec"]);
    await expect(page.locator("[data-elec-circuit]")).toHaveCount(2);
    await select(page, [2500, 3500]);
  },
  async plomberie(page, c) {
    const put = (kind, point) => ui(page, "plumb.fixture.place", { level_id: c.level, kind, point });
    const shower = await put("shower", [8400, 4800]);
    await put("washbasin", [8700, 6100]);
    await put("wc", [6900, 6700]);
    const pipe = (network, points) => ui(page, "plumb.pipe.create", { level_id: c.level, network, points });
    await pipe("cold", [[5200, 6800, 300], [8800, 6800, 300], [8800, 6100, 300]]);
    await pipe("hot", [[5200, 6720, 400], [8720, 6720, 400], [8720, 6100, 400]]);
    await trade(page, "water");
    await panels(page, ["inspector"]);
    await select(page, shower.point);
  },
  async chauffage(page, c) {
    await deselect(page);
    const hvac = (type, wall_id, position, more = {}) =>
      ui(page, "hvac.place", { type, host: wall_id ? { wall_id } : { level_id: c.level }, position, ...more });
    await hvac("radiator", c.walls[0], [2400, 100]);
    await hvac("radiator", c.walls[0], [6800, 100]);
    await hvac("extract_vent", null, [7600, 5600], { props: { airflow_m3h: 15 } });
    await trade(page, "hvac");
    await panels(page, ["energy"]);
    await page.locator("[data-energy-tab=ventilation]").click();
    await expect(page.locator(`[data-energy-row="${c.rooms[2]}"]`)).toBeVisible();
    await action(page, "fit");
  },
  async cuisine(page, c) {
    await undo(page, 3);
    // Linéaire le long du mur du haut du séjour (tracé de droite à gauche).
    const run = await ui(page, "kitchen.run.create", {
      wall_id: c.walls[2], side: "left", from: 4150, to: 7750, kind: "base", preferred_widths: [600],
    });
    const top = await ui(page, "kitchen.worktop.create", { cabinet_ids: run.cabinet_ids });
    await ui(page, "kitchen.appliance.place", { kind: "sink", worktop_id: top.worktop_id });
    await ui(page, "kitchen.appliance.place", { kind: "hob", worktop_id: top.worktop_id, point: [1900, 6600] });
    await trade(page, "kitchen_bath");
    await panels(page, ["library"]);
    await page.locator("[data-library-category]").selectOption("kitchen");
    await action(page, "fit");
  },
  async demarrer(page) {
    await trade(page, "structure");
    await panels(page, ["inspector", "library", "journal"]);
    // Mur de gauche du séjour choisi : ses propriétés sont dans le panneau de droite.
    await select(page, [0, 1500]);
  },
  async raccourcis(page) {
    await deselect(page);
    await page.locator("[data-tool=wall]").click();
    await panels(page, ["outline"]);
    await expect(page.locator("[data-outline-row]").first()).toBeVisible();
  },
  async depannage(page) {
    await page.locator("[data-tool=select]").first().click();
    await panels(page, ["help"]);
    await page.locator("[data-help-search]").fill("WebGL2");
    await page.locator("[data-help-search]").press("Enter");
    // Résultats de la recherche, et pas une page : elle contiendrait sa propre capture.
    await expect(page.locator('[data-help-result="guide.troubleshooting"]')).toBeVisible();
    await expect(page.locator("[data-help-panel]")).not.toContainText("help-panel-");
  },
  async metres(page) {
    await trade(page, "rooms");
    // Panneau du bas sur le bureau ; le navigateur n'a que la colonne de droite.
    await panels(page, ["takeoff"]);
    await expect(page.locator('[data-panel-id="takeoff"] table, [data-panel-id="takeoff"] li').first()).toBeVisible();
    await action(page, "fit");
  },
  async conformite(page, c) {
    // Escalier au giron trop court : le contrôle a un point à montrer, règle dépliée.
    await ui(page, "stair.create", {
      from_level_id: c.level, to_level_id: c.upper, shape: "straight", origin: [500, 1900], direction_deg: 0, width: 900, going: 200,
    });
    await trade(page, "structure");
    await panels(page, ["checks"]);
    await page.locator("[data-finding-explain]").first().click();
    await expect(page.locator("[data-rule-explain]").first()).toBeVisible();
    await action(page, "fit");
  },
  async "conformite-decence"(page) {
    await page.locator("[data-checks-tab=decency]").click();
    await expect(page.locator("[data-decency-dwelling]")).toHaveCount(1);
  },
  async assistant(page, c) {
    await action(page, "undo");
    await trade(page, "openings");
    await panels(page, ["journal"]);
    const { proposal_id } = await ui(page, "proposal.create", {
      title: c.text.proposal,
      steps: [
        {
          command: "window.place",
          input: { wall_id: c.walls[1], offset: 1200, width: 1200, height: 1350, sill: 900, kind: "double" },
        },
      ],
    });
    c.proposal = proposal_id;
    await action(page, "fit");
  },
  async terrain(page, c) {
    await ui(page, "proposal.discard", { proposal_id: c.proposal });
    await ui(page, "site.parcel.set", { points: [[-4000, -6000], [16000, -6000], [15000, 13000], [-4000, 12000]] });
    await trade(page, "site");
    await panels(page, ["site"]);
    await expect(page.locator("[data-site-parcel]")).toBeVisible();
    await action(page, "fit");
    // Vue élargie à la parcelle entière.
    await wheelOut(page, 260);
  },
  async feuilles(page, c) {
    const { sheet_id } = await ui(page, "sheet.create", { name: c.text.sheet, format: "A3", orientation: "landscape" });
    const { views } = await ui(page, "view.list");
    await ui(page, "viewport.add", {
      sheet_id, view_id: views[0].view_id, rect_mm: [20, 60, 260, 210], scale: "1:50",
    });
    const { titleblocks } = await ui(page, "titleblock.list");
    await ui(page, "titleblock.apply", { titleblock_id: titleblocks[0].titleblock_id, sheet_ids: [sheet_id] });
    await trade(page, "layout");
    await panels(page, ["sheets"]);
    await action(page, "fit");
    await ui(page, "ui.views.open", { view: { kind: "sheet", id: sheet_id } });
    c.sheet = sheet_id;
  },
  async export(page) {
    await page.keyboard.press("Control+e");
    await expect(page.locator("[data-export-dialog]")).toBeVisible();
    await page.locator('[data-family="model"]').click();
  },
  async "export-imprimer"(page) {
    await page.locator("[data-action=to-print]").click();
    await expect(page.locator("[data-sheet-image]")).toHaveCount(1);
  },
  async revue(page, c) {
    await page.locator("[data-export-dialog] [data-action=close]").click();
    await expect(page.locator("[data-export-dialog]")).toHaveCount(0);
    // Remarque reçue sur la fenêtre de la chambre, vue de dessus : la liste du panneau, l'objet visé
    // et la cible à l'endroit touché.
    await page.locator('[data-view-tab="plan"] .pick').click();
    await panels(page, ["issues"]);
    await ui(page, "view.3d.set_camera", { view_id: "3d", position: [6800, 690, 10000], target: [6800, 700, 0] });
    await ui(page, "issue.create", { title: c.text.remark, author: "Camille", object_ids: [c.window] });
    await page.locator("[data-issue-go]").click();
    await action(page, "fit");
  },
  async versions(page, c) {
    // La scène d'avant laisse le plan ouvert et une fenêtre choisie : retour à la feuille.
    await deselect(page);
    await ui(page, "ui.views.open", { view: { kind: "sheet", id: c.sheet } });
    await panels(page, ["inspector"]);
    // Projet enregistré : le navigateur le garde et le propose dans sa liste.
    await page.locator("[data-file=save]").click();
    await page.locator("[data-file=stored]").click();
    await expect(page.locator("[data-stored-project]")).toHaveCount(1);
  },
};

test("chaque page du guide a sa scène, chaque capture est montrée par sa page", () => {
  expect(Object.keys(SCENES).sort()).toEqual([...PAGES, ...EXTRAS].sort());
  for (const lang of Object.keys(LANGS))
    for (const name of [...PAGES, ...EXTRAS].filter((n) => n !== "index")) {
      const page = readFileSync(new URL(`../../../docs/user/${lang}/${name.split("-")[0]}.md`, import.meta.url), "utf8");
      expect(page, `${lang}/${name}`).toContain(`(/guide/captures/${lang}/${name}.png)`);
    }
});

for (const [lang, locale] of Object.entries(LANGS)) {
  test.describe(`captures ${lang}`, () => {
    test.use({ locale });

    test(`une capture par page du guide (${lang})`, async ({ page }) => {
      test.setTimeout(180_000);
      // Date fixe (cartouche) : sinon les captures changeraient chaque jour.
      await page.clock.setFixedTime(new Date("2026-01-15T10:00:00Z"));
      await page.goto("./");
      await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
      // L'application démarre sur l'écran d'accueil (S25.1) : projet neuf avant la maison.
      await newProject(page, lang);
      mkdirSync(new URL(`${lang}/`, OUT), { recursive: true });
      const [mine, other] = WALL[lang];
      const context = { text: TEXTS[lang] };
      for (const [name, scene] of Object.entries(SCENES)) {
        await test.step(name, async () => {
          await scene(page, context);
          // REQ-04 : interface dans la langue de la page.
          const text = await page.locator("body").innerText();
          expect(text).not.toMatch(new RegExp(`\\b${other}\\b`));
          if (name === "murs") await expect(page.locator("[data-tool=wall]")).toHaveAttribute("title", mine);
          // Images aussi stables que possible : pointeur dehors, sans focus ni animation, dernière
          // image de la vue présentée. Le bruit de rendu restant (quelques pixels d'une unité) est
          // ignoré par la CI (scripts/ci/same_png.py).
          await page.mouse.move(0, 0);
          await page.evaluate(() => document.activeElement?.blur?.());
          await page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))));
          await page.screenshot({ path: new URL(`${lang}/${name}.png`, OUT).pathname, animations: "disabled", caret: "hide" });
        });
      }
    });
  });
}
