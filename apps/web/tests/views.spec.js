// S24.3/REQ-14 : onglets de vues dans le navigateur, mêmes commandes que le bureau.
import { readFileSync } from "node:fs";
import { test, expect } from "@playwright/test";

const SAMPLE = new URL("../../../assets/samples/maison-de-ville.plancraft", import.meta.url);

async function start(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  // L'application démarre sur l'écran d'accueil (S25.1).
  await page.locator("[data-file=new]").click();
}

const views = (page) => page.evaluate(() => window.plancraft.backend.raw("ui_state").views);

test("REQ-14 : ouvrir la 3D, partager, outil Coupe ; mêmes onglets que le bureau", async ({ page }) => {
  await start(page);
  await expect(page.locator("[data-view-tab]")).toHaveCount(1);
  await expect(page.locator('[data-view-tab="plan"]')).toBeVisible();

  // Ouvrir la 3D depuis la barre : nouvel onglet actif ; le navigateur dit qu'il montre le plan.
  await page.locator("[data-view-open-3d]").click();
  await expect(page.locator('[data-view-tab="3d"] .pick')).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("[data-view-elsewhere]")).toBeVisible();
  // Partager : plan à gauche, 3D à droite.
  await page.locator("[data-view-split]").click();
  let v = await views(page);
  expect(v.split).toBe(true);
  expect(v.active).toEqual({ left: "plan", right: "3d" });

  // Coupe créée par le registre puis ouverte : un onglet de plus, actif à gauche.
  const id = await page.evaluate(() => {
    const p = window.plancraft;
    const level = p.backend.raw("ui_state").levels.active;
    const out = JSON.parse(p.app.call("web_execute", JSON.stringify({
      name: "section.create",
      input: { doc: p.doc(), level_id: level, line: [[0, -1000], [0, 1000]], look: "left" },
    })));
    return out.view_id;
  });
  await page.evaluate(
    (vid) => window.plancraft.backend.call("ui_call", { command: "ui.views.open", args: { view: { kind: "section", id: vid } } }),
    id,
  );
  await expect(page.locator(`[data-view-tab="${id}"] .pick`)).toHaveAttribute("aria-pressed", "true");
  v = await views(page);
  expect(v.tabs.map((t) => t.tab_id)).toEqual(["plan", "3d", id]);

  // Fermer l'onglet de la coupe.
  await page.locator(`[data-view-close="${id}"]`).click();
  await expect(page.locator("[data-view-tab]")).toHaveCount(2);
});

test("S24.21 : bande des métiers entière en fenêtre étroite", async ({ page }) => {
  await start(page);
  const band = page.locator("[data-trade-filter]");
  for (const width of [1600, 800]) {
    await page.setViewportSize({ width, height: 700 });
    const out = await band.evaluate((b) => {
      const area = b.getBoundingClientRect();
      const boxes = [...b.querySelectorAll("button")].map((x) => x.getBoundingClientRect());
      return boxes.filter((r) => r.width < 24 || r.left < area.left || r.right > area.right || r.bottom > area.bottom).length;
    });
    expect(out, `${width} px`).toBe(0);
    // Réduit à une icône, chaque bouton garde son nom.
    await expect(band.getByRole("button", { name: "Électricité" })).toBeVisible();
  }
  await expect(band.locator("[data-trade-toggle=water] [data-icon]")).toBeVisible();
  // Fenêtre du bureau à sa largeur minimale (720 px) : 180 px pour la vue, une seule rangée.
  await band.evaluate((b) => (b.style.width = "180px"));
  expect((await band.boundingBox()).height).toBeLessThanOrEqual(34);
});

test("S24.21 REQ-09 : filtres du plan retrouvés après rechargement de la page", async ({ page }) => {
  await start(page);
  const call = (name) => page.evaluate((n) => window.plancraft.backend.call(n, { path: "/Filtres.plancraft" }), name);
  await call("web_save");
  await page.locator('[data-trade-toggle="water"]').click();
  await expect(page.locator('[data-trade-toggle="water"]')).toHaveAttribute("aria-pressed", "false");
  const saved = await page.evaluate(() => Array.from(window.plancraft.app.takeFile("/Filtres.plancraft")));
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.evaluate((b) => window.plancraft.app.putFile("/Filtres.plancraft", new Uint8Array(b)), saved);
  await call("web_open");
  await expect(page.locator('[data-trade-toggle="water"]')).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator('[data-trade-toggle="rooms"]')).toHaveAttribute("aria-pressed", "true");
});

test("S24.21 : filtres du plan par métier, un seul métier, « Tout »", async ({ page }) => {
  await start(page);
  const button = (id) => page.locator(`[data-trade-toggle="${id}"]`);
  const pressed = () =>
    page.locator("[data-trade-toggle][aria-pressed=true]").evaluateAll((l) => l.map((b) => b.dataset.tradeToggle));
  const all = ["structure", "rooms", "electricity", "water", "kitchen_bath", "dimensions"];
  await expect(page.locator("[data-trade-toggle]")).toHaveText(["Murs", "Pièces", "Électricité", "Eau", "Aménagement", "Cotes"]);

  // REQ-02 : éteindre un métier ; sa pastille se vide (REQ-11).
  await button("electricity").click();
  await expect(button("electricity")).toHaveAttribute("aria-pressed", "false");
  const dot = (id) => button(id).locator(".dot").evaluate((e) => getComputedStyle(e).backgroundColor);
  expect(await dot("electricity")).toBe("rgba(0, 0, 0, 0)");
  expect(await dot("rooms")).not.toBe("rgba(0, 0, 0, 0)");

  // REQ-04 : double-clic, ce métier avec les murs et les pièces.
  await button("water").dblclick();
  await expect.poll(pressed).toEqual(["structure", "rooms", "water"]);

  // REQ-06 : un outil d'un métier masqué le montre de nouveau.
  await page.evaluate(() => window.plancraft.backend.call("ui_set_tool", { name: "outlet" }));
  await expect.poll(pressed).toEqual(["structure", "rooms", "electricity", "water"]);

  // REQ-03 : tout revient.
  await page.locator("[data-trade-all]").click();
  await expect.poll(pressed).toEqual(all);
  await expect(page.locator("[data-trade-all]")).toHaveAttribute("aria-pressed", "true");
});

test("S24.22 : arbre des objets, du panneau au plan et du plan au panneau", async ({ page }) => {
  await start(page);
  await page.evaluate((bytes) => {
    const p = window.plancraft;
    p.app.putFile("/maison.plancraft", new Uint8Array(bytes));
    p.app.call("web_open", JSON.stringify({ path: "/maison.plancraft" }));
    p.backend.changed();
  }, [...readFileSync(SAMPLE)]);
  const row = (text) => page.locator("[data-outline-row]", { hasText: text });
  const branch = (id) => page.locator(`[data-outline-row="${id}"]`);
  await expect(branch("electricity")).toBeVisible();
  const state = () => page.evaluate(() => window.plancraft.backend.raw("ui_state"));
  const history = (await state()).status.history_len;

  // REQ-01, REQ-06 : une prise choisie depuis l'arbre l'est dans la vue, l'arbre reste devant.
  await branch("electricity").click();
  await branch("electricity/sockets").click();
  const socket = row("Prise").and(page.locator("[data-object]")).first();
  await socket.click();
  await expect(socket).toHaveAttribute("aria-selected", "true");
  expect((await state()).inspector.object_id).toBe(await socket.getAttribute("data-object"));
  await expect(page.locator("[data-panel-tab=outline] .pick")).toHaveAttribute("aria-selected", "true");

  // REQ-07 : une porte cliquée sur le plan y est dépliée et surlignée.
  await page.locator("[data-outline-search]").fill("porte battante");
  const doors = page.locator("[data-outline-row][data-object]", { hasText: "Porte battante" });
  await expect(doors.first()).toBeVisible();
  const ids = await doors.evaluateAll((rows) => rows.map((r) => r.dataset.object));
  await page.locator("[data-outline-search]").fill("");
  await expect(branch("electricity")).toBeVisible();
  const spots = await page.evaluate((ids) => {
    const p = window.plancraft;
    const run = (name, input) => JSON.parse(p.app.call("web_execute", JSON.stringify({ name, input: { doc: p.doc(), ...input } })));
    const { objects } = run("project.describe", { categories: ["opening"], limit: 500 });
    const [left, low, right, top] = run("view.get", { view_id: "plan" }).visible;
    return objects.filter((o) => ids.includes(o.id)).flatMap(({ bbox: [x0, y0, x1, y1] }) => {
      // Milieu du vantail ouvert : gonds à un bout ou à l'autre, d'un côté ou de l'autre du mur.
      const [cx, cy, half] = [(x0 + x1) / 2, (y0 + y1) / 2, Math.max(x1 - x0, y1 - y0) / 2];
      const at = [-half, half].flatMap((u) => [-half, half].map((v) => [cx + u, cy + v]));
      // En part de la largeur et de la hauteur de la vue ; Y du plan vers le haut.
      return at.map(([px, py]) => ({ x: (px - left) / (right - left), y: (top - py) / (top - low) }));
    });
  }, ids);
  const canvas = page.locator("canvas[tabindex]");
  const box = await canvas.boundingBox();
  // Première porte touchée, un symbole voisin peut en couvrir une. Le clic est traité après
  // coup : attendre avant d'en essayer un autre.
  let id = null;
  for (const { x, y } of spots.filter((s) => s.x > 0 && s.x < 1 && s.y > 0 && s.y < 1)) {
    await canvas.click({ position: { x: x * box.width, y: y * box.height } });
    const hit = () => page.waitForFunction((ids) => {
      const now = window.plancraft.backend.raw("ui_state").inspector?.object_id;
      return ids.includes(now) && now;
    }, ids, { timeout: 1000 });
    id = await hit().then((h) => h.jsonValue(), () => null);
    if (id) break;
  }
  await expect(branch(id)).toHaveAttribute("aria-selected", "true");
  await expect(branch(id)).toBeInViewport();

  // REQ-09 : l'œil masque sans écrire l'historique, « Tout » remontre.
  await page.locator(`[data-outline-eye="${id}"]`).click();
  await expect(page.locator(`[data-outline-eye="${id}"]`)).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator("[data-trade-all]")).toHaveAttribute("aria-pressed", "false");
  expect((await state()).status.history_len).toBe(history);
  await page.locator("[data-trade-all]").click();
  await expect(page.locator(`[data-outline-eye="${id}"]`)).toHaveAttribute("aria-pressed", "true");

  // REQ-02 à REQ-04 : par pièce, la toiture en tête, puis les niveaux.
  await page.locator("[data-outline-group=room]").click();
  await expect(page.locator("[data-outline-row][aria-level='1']").first()).toContainText("Toiture");
  await expect(row("Rez-de-chaussée")).toBeVisible();
});

/** Ouvre la maison d'exemple dans un nouveau document. */
async function openSample(page) {
  await page.evaluate((bytes) => {
    const p = window.plancraft;
    p.app.putFile("/maison.plancraft", new Uint8Array(bytes));
    p.app.call("web_open", JSON.stringify({ path: "/maison.plancraft" }));
    p.backend.changed();
  }, [...readFileSync(SAMPLE)]);
}
const treeRow = (page, id) => page.locator(`[data-outline-row="${id}"]`);
const status = (page) => page.evaluate(() => window.plancraft.backend.raw("ui_state").status);

test("S24.22 : l'œil et M laissent l'arbre où il est", async ({ page }) => {
  await start(page);
  await openSample(page);
  await treeRow(page, "structure").click();
  await treeRow(page, "structure/walls").click();
  await page.locator("[data-outline-row][data-object][aria-level='3']").first().click();
  await expect(page.locator("[data-outline-row][aria-selected=true]")).toHaveCount(1);
  await treeRow(page, "structure").click();
  await treeRow(page, "electricity").click();
  await treeRow(page, "electricity/sockets").click();
  const socket = page.locator("[data-outline-row][data-object][aria-level='3']").nth(1);
  const id = await socket.getAttribute("data-object");
  const eye = page.locator(`[data-outline-eye="${id}"]`);
  const still = async () => {
    await expect(treeRow(page, "structure")).toHaveAttribute("aria-expanded", "false");
    await expect(treeRow(page, id)).toBeInViewport();
  };
  await eye.click();
  await expect(eye).toHaveAttribute("aria-pressed", "false");
  await still();
  // Au clavier, sur la même ligne.
  await treeRow(page, "electricity/sockets").click();
  await treeRow(page, "electricity/sockets").click();
  const tree = page.locator("[data-outline-tree]");
  await tree.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(tree).toHaveAttribute("aria-activedescendant", `outline-${id}`);
  await page.keyboard.press("m");
  await expect(eye).toHaveAttribute("aria-pressed", "true");
  await still();
  await expect(tree).toHaveAttribute("aria-activedescendant", `outline-${id}`);
});

test("S24.22 : par pièce, choisir un objet affiche son niveau", async ({ page }) => {
  await start(page);
  await openSample(page);
  await page.locator("[data-outline-group=room]").click();
  const levels = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels);
  const other = levels.levels.at(-1).level_id;
  expect(levels.active).not.toBe(other);
  await treeRow(page, other).click();
  const object = page.locator("[data-outline-row][data-object][aria-level='2']").first();
  const { history_len, modified } = await status(page);
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await expect.poll(async () => (await status(page)).level_id).toBe(other);
  // #649 : regarder un autre niveau ne modifie pas le projet.
  expect(await status(page)).toMatchObject({ history_len, modified });
});

test("S24.22 : un autre projet de même nom a son propre arbre", async ({ page }) => {
  await start(page);
  await openSample(page);
  await page.locator("[data-outline-group=room]").click();
  await expect(treeRow(page, "roof")).toBeVisible();
  // Une opération dans chacun : même nom, même nombre d'opérations, le second sans toiture.
  const execute = (name, input) =>
    page.evaluate(
      ([n, i]) => {
        const p = window.plancraft;
        const out = JSON.parse(p.app.call("web_execute", JSON.stringify({ name: n, input: { doc: p.doc(), ...i } })));
        p.backend.changed();
        return out;
      },
      [name, input],
    );
  const { level_id } = await status(page);
  await execute("wall.create", { level_id, points: [[0, 0], [1000, 0]], thickness: 200 });
  const { project, history_len } = await status(page);
  await expect(treeRow(page, "roof")).toBeVisible();
  await page.evaluate((bytes) => {
    const p = window.plancraft;
    p.app.putFile("/maison.plancraft", new Uint8Array(bytes));
    p.app.call("web_open", JSON.stringify({ path: "/maison.plancraft" }));
    const run = (name, input) => JSON.parse(p.app.call("web_execute", JSON.stringify({ name, input: { doc: p.doc(), ...input } })));
    const roofs = run("project.tree", { group_by: "room" }).nodes.find((x) => x.id === "roof");
    run("edit.delete", { ids: roofs.children.map((x) => x.object_id) });
    p.backend.changed();
  }, [...readFileSync(SAMPLE)]);
  const now = await status(page);
  expect([now.project, now.history_len]).toEqual([project, history_len]);
  await expect(treeRow(page, "roof")).toHaveCount(0);
});

test("S24.22 : recherche, branches et défilement repartent à zéro à l'ouverture d'un projet", async ({ page }) => {
  await start(page);
  await openSample(page);
  await treeRow(page, "electricity").click();
  await treeRow(page, "electricity/sockets").click();
  await page.locator("[data-outline-search]").fill("prise");
  await expect(treeRow(page, "structure")).toHaveCount(0);
  await openSample(page);
  await expect(page.locator("[data-outline-search]")).toHaveValue("");
  await expect(treeRow(page, "structure")).toBeVisible();
  await expect(treeRow(page, "electricity")).toHaveAttribute("aria-expanded", "false");
  expect(await page.locator("[data-outline-tree]").evaluate((x) => x.scrollTop)).toBe(0);
});

test("S24.23 : Toiture dans le choix des niveaux", async ({ page }) => {
  await start(page);
  const levels = page.locator("[data-levels] button");
  // REQ-02 : pas de toit, pas d'entrée.
  await expect(levels.filter({ hasText: "Toiture" })).toHaveCount(0);
  await openSample(page);
  // REQ-01 : au-dessus du dernier niveau.
  await expect(levels.last()).toHaveText("Toiture", { timeout: 20_000 });
  const before = page.locator("[data-levels] button[aria-pressed=true]");
  const name = await before.innerText();
  await page.locator("[data-level-pick=roof]").click();
  // REQ-06 : la palette Toiture s'ouvre ; les filtres par métier n'ont rien à filtrer.
  await expect(page.locator('[data-palette="roof"] [data-tool]')).toHaveText([/Toit/, /Toit d.annexe/, /Fenêtre de toit/, /Lucarne/]);
  await expect(page.locator("[data-trade-toggle]")).toHaveCount(0);
  await levels.filter({ hasText: name }).click();
  await expect(page.locator('[data-palette="roof"]')).toHaveCount(0);
  await expect(page.locator("[data-trade-toggle]").first()).toBeVisible();

  // Un toit choisi dans l'arbre reste au plan de toiture ; un autre objet en fait sortir, même
  // au niveau que la toiture couvre.
  const shown = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").levels.roof.shown);
  await page.locator("[data-level-pick=roof]").click();
  await page.locator("[data-outline-group=room]").click();
  await page.locator('[data-outline-row="roof"]').click();
  await page.locator("[data-outline-row][data-object][aria-level='2']").last().click();
  await expect(page.locator("[data-outline-row][aria-selected=true]")).not.toHaveCount(0);
  expect(await shown()).toBe(true);
  await page.locator("[data-outline-group=category]").click();
  await treeRow(page, "structure").click();
  await treeRow(page, "structure/walls").click();
  await page.locator("[data-outline-row][data-object][aria-level='3']").first().click();
  await expect.poll(shown).toBe(false);

  // Un outil d'un autre métier ramène au niveau couvert, du rail comme du clavier.
  await page.locator("[data-level-pick=roof]").click();
  await page.locator('[data-trade="structure"]').click();
  await page.locator('[data-tool="wall"]').click();
  await expect.poll(shown).toBe(false);
  await expect(before).toHaveText("Étage");
  await expect(page.locator('[data-palette="structure"]')).toBeVisible();
  // L'outil en main est lâché quand la toiture s'affiche.
  await page.locator("[data-level-pick=roof]").click();
  await expect(page.locator("[data-active-tool]")).toHaveCount(0);
  await page.keyboard.press("m");
  await expect.poll(shown).toBe(false);
});

test("Toit qui ne suit plus les murs : signalé en bas, expliqué dans les propriétés", async ({ page }) => {
  await start(page);
  await openSample(page);
  const execute = (name, input) =>
    page.evaluate(
      ([n, i]) => {
        const p = window.plancraft;
        const out = JSON.parse(p.app.call("web_execute", JSON.stringify({ name: n, input: { doc: p.doc(), ...i } })));
        p.backend.changed();
        return out;
      },
      [name, input],
    );
  const alert = page.locator("[data-roof-alert]");
  await expect(treeRow(page, "structure")).toBeVisible({ timeout: 20_000 });
  await expect(alert).toHaveCount(0);
  const { roofs } = await execute("roof.list", {});
  const { roof_id, computed } = roofs[0];
  for (let k = 0; k < computed.edges.length; k++) await execute("roof.edge.set", { roof_id, edge_index: k, kind: "gable" });
  await expect(alert).toHaveText(/Toit à vérifier/);
  await alert.click();
  await expect(page.locator('[data-roof-notice="levels-notice-roof-sides-ignored"]')).toBeVisible();
  await expect(page.getByText("Cet objet n'a pas de propriété")).toHaveCount(0);
  // Côtés remis comme avant : l'avertissement part.
  for (const [k, e] of computed.edges.entries()) await execute("roof.edge.set", { roof_id, edge_index: k, kind: e.kind });
  await expect(alert).toHaveCount(0);
});

test("S24.23 : « Toiture » lisible en fenêtre étroite", async ({ page }) => {
  await start(page);
  await openSample(page);
  await page.locator("[data-level-pick=roof]").click();
  await page.setViewportSize({ width: 800, height: 700 });
  // La barre passe à une liste déroulante quand les niveaux ne tiennent pas.
  const level = page.locator("select[data-level]");
  await expect(level).toBeVisible();
  // Largeur donnée à la liste, comparée à celle qu'elle prendrait sans contrainte.
  const [got, wanted] = await level.evaluate((x) => {
    const got = x.getBoundingClientRect().width;
    const free = x.cloneNode(false);
    free.append(new Option(x.selectedOptions[0].textContent));
    free.style.cssText = "position: absolute; flex: none; width: max-content";
    x.parentElement.append(free);
    const wanted = free.getBoundingClientRect().width;
    free.remove();
    return [got, wanted];
  });
  expect(got).toBeGreaterThanOrEqual(wanted - 1);
});
