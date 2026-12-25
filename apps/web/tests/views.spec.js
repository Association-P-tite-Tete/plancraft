// S24.3/REQ-14 : onglets de vues dans le navigateur, mêmes commandes que le bureau.
import { test, expect } from "@playwright/test";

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
