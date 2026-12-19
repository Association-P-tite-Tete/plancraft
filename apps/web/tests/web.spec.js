// S14.2 : application navigateur, essais dans les navigateurs (Playwright).
import { test, expect } from "@playwright/test";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const COMMANDS = JSON.parse(readFileSync(new URL("./commands.json", import.meta.url), "utf8")).commands;

/** Ouvre l'application et attend la fin du démarrage. */
async function start(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  page.on("console", (m) => m.type() === "error" && console.log("console :", m.text()));
  const t0 = Date.now();
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  return Date.now() - t0;
}

const call = (page, name, args = {}) =>
  page.evaluate(([n, a]) => JSON.parse(window.plancraft.app.call(n, JSON.stringify(a))), [name, args]);

/** Murs du document affiché. */
const walls = (page) =>
  page.evaluate(() => {
    const p = window.plancraft;
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "wall.list", input: { doc: p.doc() } }))).walls.length;
  });

/**
 * Requêtes vers l'extérieur de la page. Les fichiers de l'application elle-même (police chargée
 * quand un texte s'en sert pour la première fois) ne sont pas des envois vers un serveur.
 */
function outgoing(page) {
  const requests = [];
  page.on("request", (r) => {
    const url = new URL(r.url());
    const own = url.origin === new URL(page.url()).origin && url.pathname.includes("/assets/");
    if (!/^(blob|data):/.test(r.url()) && !own) requests.push(r.url());
  });
  return requests;
}

test("REQ-01, REQ-05 : chargée sans installation, vue dessinée par WebGPU ou WebGL2", async ({ page }) => {
  const ms = await start(page);
  test.info().annotations.push({ type: "chargement", description: `${ms} ms` });
  const gpu = await page.getAttribute("html", "data-gpu");
  expect(["webgpu", "webgl2"]).toContain(gpu);
  await expect(page.locator("[data-no-gpu]")).toHaveCount(0);
  await expect(page.locator("[data-project]")).toHaveText("Nouveau projet");
  // Mur tracé à la souris dans le canevas, comme sur le bureau.
  await page.locator("[data-tool=wall]").click();
  const view = page.locator("canvas[tabindex]");
  const box = await view.boundingBox();
  await view.click({ position: { x: box.width * 0.25, y: box.height / 2 } });
  await page.mouse.move(box.x + box.width * 0.75, box.y + box.height / 2);
  await view.click({ position: { x: box.width * 0.75, y: box.height / 2 } });
  await page.keyboard.press("Enter");
  await expect(page.locator(".log")).toContainText("wall.create");
  expect(await walls(page)).toBe(1);
});

test("REQ-02 : même registre que le bureau, exports compris (S14.22/REQ-08)", async ({ page }) => {
  await start(page);
  const out = await call(page, "web_execute", { name: "command.list", input: {} });
  const names = out.commands.map((c) => c.name).filter((n) => !n.startsWith("test."));
  expect(names.sort()).toEqual([...COMMANDS].sort());
});

test("REQ-03, REQ-04 : ouvrir, modifier, enregistrer sur le disque ; aucune requête réseau", async ({ page, browserName }) => {
  await start(page);
  const requests = outgoing(page);
  await page.evaluate(() => {
    const p = window.plancraft;
    const levels = p.backend.raw("ui_state").levels;
    p.app.call("web_execute", JSON.stringify({
      name: "wall.create",
      input: { doc: p.doc(), level_id: levels.active, points: [[0, 0], [5000, 0]], thickness: 200 },
    }));
  });
  // Enregistrer sous : fichier sur le disque (téléchargement si le navigateur n'a pas de
  // sélecteur d'enregistrement) et copie gardée dans le navigateur.
  await page.evaluate(() => { window.showSaveFilePicker = undefined; });
  const [download] = await Promise.all([page.waitForEvent("download"), page.locator("[data-file=save_as]").click()]);
  // Dossier temporaire au nom simple : le dossier de sortie du test porte des accents.
  const path = join(mkdtempSync(join(tmpdir(), "plancraft-web-")), "projet.plancraft");
  await download.saveAs(path);
  const bytes = readFileSync(path);
  expect(bytes.subarray(0, 2).toString()).toBe("PK");
  // Copie gardée dans le navigateur, là où il écrit dans son stockage privé (pas WebKit sous
  // Playwright).
  const kept = await page.evaluate(() => window.plancraft.storage.list().catch(() => []));
  await page.locator("[data-file=stored]").click();
  await expect(page.locator("[data-stored-project]")).toHaveCount(kept.length);
  if (browserName !== "webkit") expect(kept).toEqual(["Nouveau projet.plancraft"]);
  await page.locator("[data-file=stored]").click();

  // Nouveau projet, puis réouverture du fichier enregistré depuis le disque.
  await page.locator("[data-file=new]").click();
  expect(await walls(page)).toBe(0);
  await page.evaluate(() => { window.showOpenFilePicker = undefined; });
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("[data-file=open]").click()]);
  await chooser.setFiles(path);
  await expect.poll(() => walls(page)).toBe(1);
  expect(requests).toEqual([]);
});

test("REQ-08 : relance sans réseau après un premier chargement", async ({ page, context, browserName }) => {
  test.skip(browserName === "webkit", "service worker non pris en charge par WebKit sous Playwright");
  await start(page);
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.reload();
  await page.waitForSelector("html[data-ready=true]");
  await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller))).toBe(true);
  await context.setOffline(true);
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await expect(page.locator("[data-project]")).toHaveText("Nouveau projet");
  await context.setOffline(false);
});

test("S14.22 REQ-01, REQ-03 : export DXF et SVG depuis le menu, téléchargés sans réseau", async ({ page }) => {
  await start(page);
  const requests = outgoing(page);
  await page.evaluate(() => {
    const p = window.plancraft;
    const levels = p.backend.raw("ui_state").levels;
    p.app.call("web_execute", JSON.stringify({
      name: "wall.create",
      input: { doc: p.doc(), level_id: levels.active, points: [[0, 0], [5000, 0]], thickness: 200 },
    }));
  });
  // Menu d'export de S14.22 remplacé par le dialogue Exporter (S24.16).
  for (const [format, head] of [["dxf", "SECTION"], ["svg", "<svg"]]) {
    await page.locator("[data-file=export]").click();
    const dialog = page.locator("[data-export-dialog=export]");
    await dialog.locator(`[data-format=${format}]`).click();
    const [download] = await Promise.all([page.waitForEvent("download"), dialog.locator("[data-action=export]").click()]);
    expect(download.suggestedFilename()).toBe(`Nouveau projet.${format}`);
    await dialog.locator("[data-action=close]").click();
    const path = join(mkdtempSync(join(tmpdir(), "plancraft-web-")), `plan.${format}`);
    await download.saveAs(path);
    expect(readFileSync(path, "utf8")).toContain(head);
  }
  expect(requests).toEqual([]);
});
