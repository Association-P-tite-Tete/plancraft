// S24.16 : dialogue Exporter et imprimer dans le navigateur (Playwright).
import { test, expect } from "@playwright/test";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

async function start(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
}

test("REQ-01, REQ-05 : exporter télécharge le fichier écrit par le cœur", async ({ page }) => {
  await start(page);
  await page.evaluate(() => {
    const p = window.plancraft;
    const levels = p.backend.raw("ui_state").levels;
    p.app.call("web_execute", JSON.stringify({
      name: "wall.create",
      input: { doc: p.doc(), level_id: levels.active, points: [[0, 0], [5000, 0]], thickness: 200 },
    }));
  });
  await page.locator("[data-file=export]").click();
  const dialog = page.locator("[data-export-dialog=export]");
  await expect(dialog).toBeVisible();
  // REQ-01 : seulement les formats dont la commande est dans le navigateur.
  const formats = await dialog.locator("[data-format]").evaluateAll((els) => els.map((e) => e.dataset.format));
  const commands = await page.evaluate(() =>
    JSON.parse(window.plancraft.app.call("web_execute", JSON.stringify({ name: "command.list", input: {} }))).commands.map((c) => c.name),
  );
  expect(formats).toContain("gltf");
  // S14.22 : le navigateur a les mêmes exports 2D que le bureau.
  expect(commands).toContain("export.pdf");
  for (const f of ["pdf", "dxf", "svg", "png_view"]) expect(formats).toContain(f);
  expect(formats).not.toContain("dwg");
  await dialog.locator("[data-format=gltf]").click();
  const [download] = await Promise.all([page.waitForEvent("download"), dialog.locator("[data-action=export]").click()]);
  expect(download.suggestedFilename()).toBe("Nouveau projet.glb");
  const path = join(mkdtempSync(join(tmpdir(), "plancraft-export-")), "projet.glb");
  await download.saveAs(path);
  expect(readFileSync(path).subarray(0, 4).toString()).toBe("glTF");
  await expect(dialog.locator("[data-export-notice]")).toBeVisible();
  await dialog.locator("[data-action=close]").click();
  await expect(dialog).toHaveCount(0);
});

test("S14.22 REQ-02 à REQ-04, REQ-09 : DXF, SVG et PNG téléchargés sans réseau", async ({ page }) => {
  await start(page);
  await page.evaluate(() => {
    const p = window.plancraft;
    const levels = p.backend.raw("ui_state").levels;
    p.app.call("web_execute", JSON.stringify({
      name: "wall.create",
      input: { doc: p.doc(), level_id: levels.active, points: [[0, 0], [5000, 0]], thickness: 200 },
    }));
  });
  await page.locator("[data-file=export]").click();
  const dialog = page.locator("[data-export-dialog=export]");
  await expect(dialog).toBeVisible();
  const requests = [];
  page.on("request", (r) => {
    // Les fichiers de l'application elle-même (police au premier usage) ne sont pas des envois.
    const own = new URL(r.url()).pathname.includes("/assets/");
    if (!/^(blob|data):/.test(r.url()) && !own) requests.push(r.url());
  });
  for (const [format, ext, head] of [["dxf", "dxf", "SECTION"], ["svg", "svg", "<svg"], ["png_view", "png", "PNG"]]) {
    await dialog.locator(`[data-format=${format}]`).click();
    const [download] = await Promise.all([page.waitForEvent("download"), dialog.locator("[data-action=export]").click()]);
    expect(download.suggestedFilename()).toBe(`Nouveau projet.${ext}`);
    const path = join(mkdtempSync(join(tmpdir(), "plancraft-export-")), `plan.${ext}`);
    await download.saveAs(path);
    expect(readFileSync(path, "latin1")).toContain(head);
  }
  expect(requests).toEqual([]);
});

test("Ctrl+P ouvre le dialogue Imprimer de PlanCraft", async ({ page }) => {
  await start(page);
  await page.locator("canvas").first().focus();
  await page.keyboard.press("Control+p");
  const dialog = page.locator("[data-export-dialog=print]");
  await expect(dialog).toBeVisible();
  const canPrint = await page.evaluate(() => window.plancraft.backend.raw("ui_export_dialog").can_print);
  expect(canPrint).toBe(true);
  // REQ-12 : la mention de la taille réelle accompagne le bouton Imprimer.
  await expect(dialog.locator("[data-print-scale]")).toHaveCount(canPrint ? 1 : 0);
  await expect(dialog.locator("[data-action=print]")).toHaveCount(canPrint ? 1 : 0);
});
