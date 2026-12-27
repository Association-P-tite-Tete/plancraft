// S24.6 : panneau Niveaux et calques dans le navigateur (même composant que le bureau, INV-2).
import { test, expect } from "@playwright/test";

test("S24.6 : ajouter un niveau au-dessus, masquer un calque, annuler", async ({ page }) => {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  // L'application démarre sur l'écran d'accueil (S25.1).
  await page.locator("[data-file=new]").click();
  await page.locator("[data-panels-menu]").click();
  await page.locator("[data-panel-open=levels]").click();
  const panel = page.locator("[data-levels-panel]");
  await expect(panel.locator("[data-level]")).toHaveCount(1);
  await panel.locator("[data-level-add=above]").click();
  await panel.locator("[data-new-ok]").click();
  await expect(panel.locator("[data-level]")).toHaveCount(2);
  await panel.locator("[data-levels-tab=layers]").click();
  const first = panel.locator("[data-layer]").first();
  await first.locator("[data-layer-visible]").uncheck();
  await expect(first.locator("[data-layer-visible]")).not.toBeChecked();
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "undo" }));
  await expect(first.locator("[data-layer-visible]")).toBeChecked();
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "undo" }));
  await panel.locator("[data-levels-tab=levels]").click();
  await expect(panel.locator("[data-level]")).toHaveCount(1);
});
