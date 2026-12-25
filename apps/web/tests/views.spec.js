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

  // REQ-07 : une porte choisie hors de l'arbre y est dépliée et surlignée.
  await page.locator("[data-outline-search]").fill("porte battante");
  const door = page.locator("[data-outline-row][data-object]").first();
  await expect(door).toContainText("Porte battante");
  const id = await door.getAttribute("data-object");
  await page.locator("[data-outline-search]").fill("");
  await expect(branch("electricity")).toBeVisible();
  await page.evaluate(
    (x) => window.plancraft.backend.call("ui_call", { command: "selection.set", args: { object_ids: [x], mode: "replace" } }),
    id,
  );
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
