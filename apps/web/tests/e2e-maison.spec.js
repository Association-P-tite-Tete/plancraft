// S26.3 : scénario de bout en bout dans le navigateur, d'un gabarit A3 ouvert par le bouton Ouvrir
// jusqu'au PDF coté, à la souris et au clavier seulement (REQ-01) : jusqu'au contrôle du modèle
// (REQ-06), l'essai n'appelle aucune commande ; il lit seulement `view.get` pour convertir les mm
// en pixels (helpers/plan.js).
//
// Le gabarit `fixtures/maison-a3.plancraft` (projet vide, feuille A3 paysage portant la vue plan
// à 1:50 centrée sur la maison) est régénéré par
// `plancraft-cli run apps/web/tests/fixtures/maison-a3.json` depuis `apps/web/tests/fixtures/`.
import { test, expect } from "@playwright/test";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { getDocument } from "pdfjs-dist/legacy/build/pdf.mjs";
import { planFrame, hover, click, type, drawn } from "./helpers/plan.js";

const here = dirname(fileURLToPath(import.meta.url));
const TEMPLATE = join(here, "fixtures", "maison-a3.plancraft");

// Fenêtre assez grande pour voir toute la maison à 1:50 ; REQ-11 : moins de 3 minutes.
test.use({ viewport: { width: 1600, height: 1000 } });
test.setTimeout(180_000);

/** Point en pt PDF → mm. */
const mm = (pt) => (pt * 25.4) / 72;

async function tool(page, name) {
  await drawn(page, () => page.locator(`[data-tool=${name}]`).first().click());
}

test("REQ-01 à REQ-08 : une maison dessinée à la souris jusqu'au PDF A3 coté", async ({ page }) => {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  page.on("console", (m) => {
    if (m.type() === "error" || m.type() === "warning") console.log(`console ${m.type()} :`, m.text());
  });
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });

  // Ouvrir le gabarit comme un utilisateur : bouton Ouvrir, choix du fichier.
  await page.evaluate(() => { window.showOpenFilePicker = undefined; });
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.locator("[data-file=open]").click()]);
  await chooser.setFiles(TEMPLATE);
  await expect(page.locator("[data-project]")).toHaveText("Maison");
  const plan = await planFrame(page);

  // REQ-02 : 4 murs de 10 × 8 m, longueurs tapées avec leur unité (le projet compte en cm), chaîne fermée par un clic sur le départ.
  await tool(page, "wall");
  await click(page, plan, [0, 0]);
  await hover(page, plan, [10000, 0]);
  await type(page, "10m");
  await hover(page, plan, [10000, 8000]);
  await type(page, "8m");
  await hover(page, plan, [0, 8000]);
  await type(page, "10m");
  await click(page, plan, [0, 0]);

  // REQ-03 : une cloison d'un mur à l'autre, terminée par Entrée.
  await tool(page, "partition");
  await click(page, plan, [6000, 0]);
  await click(page, plan, [6000, 8000]);
  await drawn(page, () => page.keyboard.press("Enter"));

  // REQ-04 : une porte et deux fenêtres posées par clic sur les murs.
  await page.locator("[data-trade=openings]").click();
  await tool(page, "door");
  await click(page, plan, [3000, 0]);
  await tool(page, "window");
  await click(page, plan, [2500, 8000]);
  await click(page, plan, [8000, 8000]);
  await drawn(page, () => page.keyboard.press("Escape"));

  // REQ-05 : annuler puis rétablir la dernière fenêtre redonne le même plan.
  const view = page.locator("main.view");
  // En CI, la capture WebKit du canevas restait sur l'image d'avant l'annulation alors que le
  // journal l'affichait : avant chaque capture, la souris bouge d'un pixel sur une marge vide du
  // plan (aucun objet sous le pointeur) pour provoquer une nouvelle composition.
  const box = await view.boundingBox();
  let nudge = 0;
  const shot = async () => {
    nudge = 1 - nudge;
    await page.mouse.move(box.x + 12 + nudge, box.y + box.height / 2);
    return view.screenshot();
  };
  const before = await shot();
  const same = async () => (await shot()).equals(before);
  await drawn(page, () => page.keyboard.press("Control+z"));
  await expect.poll(same).toBe(false);
  await drawn(page, () => page.keyboard.press("Control+Shift+z"));
  await expect.poll(same).toBe(true);

  // REQ-06 : le modèle contient 5 murs, 2 pièces, 3 baies (première lecture d'état).
  const described = await page.evaluate(() => {
    const p = window.plancraft;
    const input = { doc: p.doc() };
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "project.describe", input })));
  });
  const count = (...categories) => described.objects.filter((o) => categories.includes(o.category)).length;
  expect(count("wall", "partition")).toBe(5);
  expect(count("room")).toBe(2);
  expect(count("door", "window")).toBe(3);

  // REQ-07 : PDF de la feuille A3 par la fenêtre Imprimer.
  await page.locator("[data-file=print]").click();
  const dialog = page.locator("[data-export-dialog=print]");
  await dialog.locator("[data-print-target=pdf]").click();
  await expect(dialog.locator("[data-sheet]")).toHaveCount(1);
  await expect(dialog.locator("[data-sheet]")).toBeChecked();
  const [download] = await Promise.all([page.waitForEvent("download"), dialog.locator("[data-action=export]").click()]);
  expect(download.suggestedFilename()).toBe("Maison.pdf");
  const path = join(mkdtempSync(join(tmpdir(), "plancraft-e2e-")), "maison.pdf");
  await download.saveAs(path);

  // REQ-08 : une page de 420 × 297 mm portant les cotes de la maison (fr : virgule décimale). Les
  // chaînes extérieures cotent les faces : murs de 20 cm tracés à 10 × 8 m d'axe en axe, soit
  // 10,20 × 8,20 m hors tout (le gabarit cote en m au centimètre près).
  const pdf = await getDocument({ data: new Uint8Array(readFileSync(path)), isEvalSupported: false }).promise;
  expect(pdf.numPages).toBe(1);
  const page1 = await pdf.getPage(1);
  const [x0, y0, x1, y1] = page1.view;
  expect(Math.round(mm(x1 - x0))).toBe(420);
  expect(Math.round(mm(y1 - y0))).toBe(297);
  const text = (await page1.getTextContent()).items.map((i) => i.str).join(" ");
  expect(text).toContain("10,20");
  expect(text).toContain("8,20");
  // Le PDF porte les noms des pièces, et aucune cote parasite de quelques millimètres (#545).
  expect(text).toContain("Pièce 1");
  expect(text).toContain("Pièce 2");
  expect(text).not.toMatch(/(^|\s)0,0\d(\s|$)/);
});
