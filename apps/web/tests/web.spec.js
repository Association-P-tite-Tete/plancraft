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

/** Projet neuf par le bouton Nouveau de la barre de fichiers (l'application démarre sur
 * l'écran d'accueil, S25.1). */
async function newProject(page) {
  await page.locator("[data-file=new]").click();
  await expect(page.locator("[data-project]")).toHaveText("Nouveau projet");
}

const call = (page, name, args = {}) =>
  page.evaluate(([n, a]) => JSON.parse(window.plancraft.app.call(n, JSON.stringify(a))), [name, args]);

/** Murs du document affiché. */
const walls = (page) =>
  page.evaluate(() => {
    const p = window.plancraft;
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "wall.list", input: { doc: p.doc() } }))).walls.length;
  });

test("REQ-01, REQ-05 : chargée sans installation, vue dessinée par WebGPU ou WebGL2", async ({ page }) => {
  const ms = await start(page);
  test.info().annotations.push({ type: "chargement", description: `${ms} ms` });
  const gpu = await page.getAttribute("html", "data-gpu");
  expect(["webgpu", "webgl2"]).toContain(gpu);
  await expect(page.locator("[data-no-gpu]")).toHaveCount(0);
  await newProject(page);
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

test("REQ-02 : même registre que le bureau (moins les relectures d'image)", async ({ page }) => {
  await start(page);
  const out = await call(page, "web_execute", { name: "command.list", input: {} });
  const names = out.commands.map((c) => c.name).filter((n) => !n.startsWith("test."));
  expect(names.sort()).toEqual([...COMMANDS].sort());
});

test("REQ-03, REQ-04 : ouvrir, modifier, enregistrer sur le disque ; aucune requête réseau", async ({ page, browserName }) => {
  await start(page);
  await newProject(page);
  const requests = [];
  page.on("request", (r) => {
    if (!/^(blob|data):/.test(r.url())) requests.push(r.url());
  });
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
  await expect(page.locator("[data-home]")).toBeVisible();
  await context.setOffline(false);
});

test("S25.2 REQ-12, REQ-13 : préférences gardées dans le navigateur, fenêtre par Ctrl+,", async ({ page }) => {
  await start(page);
  await page.keyboard.press("Control+Comma");
  const modal = page.locator("[data-prefs-modal]");
  await expect(modal).toBeVisible();
  await expect(modal.locator("[data-prefs-group]")).toHaveCount(6);
  await modal.locator("[data-pref='units.length'] select").selectOption("cm");
  await expect
    .poll(() => page.evaluate(() => localStorage.getItem("plancraft.preferences")))
    .toContain('"cm"');
  // Recharger pendant que le service worker met encore la page en cache interrompt le
  // chargement du module WebAssembly : attendre qu'il contrôle la page.
  await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller))).toBe(true);
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  const out = await call(page, "web_execute", { name: "prefs.get", input: { keys: ["units.length"] } });
  expect(out.values["units.length"]).toBe("cm");
});

test("S25.1 : écran d'accueil sans projet, récents du navigateur, nouveau projet guidé", async ({ page, browserName }) => {
  await start(page);
  // REQ-01 : sans projet, l'écran d'accueil remplace la vue.
  await expect(page.locator("[data-home]")).toBeVisible();
  // REQ-08 à REQ-12 : assistant, Créer inactif tant que le nom est vide.
  await page.locator("[data-home-new]").click();
  await expect(page.locator("[data-newproject-create]")).toBeDisabled();
  await expect(page.locator("[data-newproject-reason]")).toBeVisible();
  await page.locator("[data-newproject-name]").fill("Essai");
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-newproject]")).toHaveAttribute("data-step", "country");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await page.locator("[data-newproject-levels]").fill("2");
  await page.locator("[data-newproject-basement]").check();
  await page.locator("[data-newproject-create]").click();
  await expect(page.locator("[data-home]")).toHaveCount(0);
  await expect(page.locator("[data-project]")).toHaveText("Essai");
  const levels = await page.evaluate(() => window.plancraft.backend.raw("ui_state").levels.levels.length);
  expect(levels).toBe(3);

  // REQ-13 : deux projets gardés dans le navigateur, deux récents, relus au lancement suivant.
  test.skip(browserName === "webkit", "WebKit n'écrit pas dans son stockage privé sous Playwright");
  await page.evaluate(() => { window.showSaveFilePicker = undefined; });
  await Promise.all([page.waitForEvent("download"), page.locator("[data-file=save_as]").click()]);
  await newProject(page);
  await Promise.all([page.waitForEvent("download"), page.locator("[data-file=save_as]").click()]);
  await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller))).toBe(true);
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  const recent = page.locator("[data-recent]");
  await expect(recent).toHaveCount(2);
  await expect(recent.first()).toHaveAttribute("data-exists", "true");
  await recent.nth(1).locator("button.open").click();
  await expect(page.locator("[data-project]")).toHaveText("Essai");
});
