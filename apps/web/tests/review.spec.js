// S14.17 : page de revue, de l'export au retour des remarques dans le projet (Playwright).
import { test, expect } from "@playwright/test";
import { createRequire } from "node:module";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const HOUSE = readFileSync(new URL("../../../assets/samples/maison-de-ville.plancraft", import.meta.url));
const dir = () => mkdtempSync(join(tmpdir(), "plancraft-revue-"));

const exec = (page, name, input = {}) =>
  page.evaluate(
    ([n, i]) => {
      const p = window.plancraft;
      return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: n, input: { doc: p.doc(), ...i } })));
    },
    [name, input],
  );

/** Fichier téléchargé par `action`, écrit sous `name` : sans réglage de langue, Chromium remplace un
 *  nom accentué par « download ». */
async function saved(page, name, action) {
  const [download] = await Promise.all([page.waitForEvent("download"), action()]);
  const path = join(dir(), name);
  await download.saveAs(path);
  return path;
}

test("un plan partagé, commenté dans un navigateur, revient dans le projet", async ({ page, context }) => {
  test.setTimeout(180_000);
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  await page.evaluate((bytes) => {
    const p = window.plancraft;
    p.app.putFile("/maison.plancraft", new Uint8Array(bytes));
    p.app.call("web_open", JSON.stringify({ path: "/maison.plancraft" }));
    p.backend.changed();
  }, [...HOUSE]);
  // Un mur de 2,57 m à part, pour la mesure (REQ-04).
  const [ground] = (await exec(page, "level.list")).levels.filter((l) => l.elevation === 0);
  await exec(page, "wall.create", { level_id: ground.level_id, points: [[-6000, -3000], [-3430, -3000]], thickness: 200 });

  // REQ-01 : export depuis le dialogue, une seule feuille.
  await page.locator("[data-file=export]").click();
  const dialog = page.locator("[data-export-dialog=export]");
  await dialog.locator("[data-format=review]").click();
  await expect(dialog.locator("[data-export-hint]")).toBeVisible();
  await expect(dialog.locator('[data-option=include_hidden]')).toBeVisible();
  const sheets = dialog.locator("[data-sheet]");
  for (let i = 1; i < (await sheets.count()); i++) await sheets.nth(i).uncheck();
  const file = await saved(page, "revue.html", () => dialog.locator("[data-action=export]").click());
  await dialog.locator("[data-action=close]").click();

  // La page s'ouvre seule, depuis le disque, sans rien demander au réseau (REQ-08).
  const review = await context.newPage();
  const requests = [];
  review.on("request", (r) => requests.push(r.url()));
  review.on("pageerror", (e) => requests.push(e.message));
  const url = pathToFileURL(file).href;
  await review.goto(url);
  await review.waitForSelector("html[data-ready]");
  await expect(review.locator("svg[data-level]:not([hidden])")).toHaveCount(1);

  // REQ-02 : deux outils, aucun qui dessine.
  expect(await review.locator("button[data-tool]").evaluateAll((b) => b.map((x) => x.dataset.tool))).toEqual(["measure", "remark"]);

  // REQ-03 : prises et éclairages masqués avec leur métier.
  const elec = review.locator('svg[data-level]:not([hidden]) g[data-t="electricity"]');
  expect(await elec.count()).toBeGreaterThan(0);
  await expect(elec.first()).toBeVisible();
  await review.locator("#trades input[value=electricity]").uncheck();
  await expect(elec.first()).toBeHidden();
  await review.locator("#trades input[value=electricity]").check();

  /** Point du projet, en pixels de la page. */
  const at = ([x, y]) =>
    review.evaluate(
      ([mx, my]) => {
        const svg = document.querySelector("svg[data-level]:not([hidden])");
        const level = JSON.parse(document.getElementById("review-data").textContent).levels.find((l) => l.id === svg.dataset.level);
        const [vx, vy, vw] = svg.getAttribute("viewBox").split(" ").map(Number);
        const box = document.getElementById("stage").getBoundingClientRect();
        const k = vw / document.getElementById("stage").clientWidth;
        return [box.left + (mx - level.extent[0] - vx) / k, box.top + (level.extent[3] - my - vy) / k];
      },
      [x, y],
    );

  // REQ-04 : deux points visés à un pixel près, accrochés aux bouts du mur.
  await review.locator("button[data-tool=measure]").click();
  await review.mouse.click(...(await at([-6000, -2900])).map((v) => v + 1));
  await review.mouse.click(...(await at([-3430, -2900])).map((v) => v - 1));
  // Projet en centimètres.
  await expect(review.locator("#distance")).toHaveText("257,0 cm");

  // REQ-05 : remarque sur la buanderie, avec auteur et date, gardée après rechargement.
  const rooms = (await exec(page, "room.list", { level_id: ground.level_id })).rooms;
  const room = rooms.find((r) => r.name === "Buanderie");
  const spot = (await exec(page, "object.get", { object_id: room.room_id })).object;
  const bbox = spot.bbox;
  await review.locator("button[data-tool=remark]").click();
  await review.mouse.click(...(await at([(bbox[0] + bbox[2]) / 2, (bbox[1] + bbox[3]) / 2])));
  await review.locator("#text").fill("Un <évier> ici ?\nMerci");
  await review.locator("#author").fill("Camille");
  await review.locator("#form button[type=submit]").click();
  await expect(review.locator(".pin[data-pin]")).toHaveText("1");
  await review.reload();
  const remark = review.locator("li[data-remark]");
  await expect(remark).toHaveCount(1);
  await expect(remark).toContainText("Camille");
  await expect(remark).toContainText(String(new Date().getFullYear()));

  // Remarque au clavier, hors de tout objet : le clavier reste sur le plan.
  await review.locator("button[data-tool=remark]").click();
  await review.mouse.click(...(await at([-5000, -2000])));
  await review.locator("#text").fill("Rien ici");
  await review.locator("#form button[type=submit]").press("Enter");
  expect(await review.evaluate(() => document.activeElement.id)).toBe("stage");
  await expect(remark).toHaveCount(2);

  // Un mur masqué n'accroche plus la mesure.
  await review.locator("#trades input[value=structure]").uncheck();
  await review.locator("button[data-tool=measure]").click();
  await review.mouse.click(...(await at([-6000, -2900])).map((v) => v + 5));
  await review.mouse.click(...(await at([-3430, -2900])).map((v) => v - 5));
  await expect(review.locator("#distance")).not.toHaveText("257,0 cm");
  await review.locator("#trades input[value=structure]").check();
  await review.locator("button[data-tool=measure]").click();

  // Accessibilité, puis REQ-07 : feuilles en PDF.
  await review.evaluate(readFileSync(AXE, "utf8"));
  const { violations } = await review.evaluate((tags) => window.axe.run(document, { runOnly: tags }), TAGS);
  expect(violations.map((v) => `${v.id} : ${v.nodes[0].html}`)).toEqual([]);
  const pdf = await saved(review, "feuilles.pdf", () => review.locator("#pdf").click());
  expect(readFileSync(pdf).subarray(0, 5).toString()).toBe("%PDF-");

  // REQ-06 : le fichier renvoyé s'ouvre dans le projet, le panneau mène à l'endroit.
  const bcf = await saved(review, "remarques.bcf", () => review.locator("#send").click());
  expect(requests.filter((u) => u !== url && !/^(blob|data):/.test(u))).toEqual([]);
  await review.close();
  const data = await page.evaluateHandle(([n, b]) => {
    const dt = new DataTransfer();
    dt.items.add(new File([new Uint8Array(b)], n));
    return dt;
  }, ["remarques.bcf", [...readFileSync(bcf)]]);
  for (const e of ["dragenter", "dragover", "drop"]) await page.dispatchEvent(".web", e, { dataTransfer: data });
  const row = page.locator("[data-issues-panel] [data-issue-row]");
  await expect(row).toHaveCount(2);
  const first = row.filter({ hasText: "Un <évier> ici ?" });
  await expect(first).toContainText("Camille");
  const { issues } = await exec(page, "issue.list");
  const issue = issues.find((i) => i.object_ids.length);
  expect(issue.missing_guids).toEqual([]);
  expect(issue.level_id).toBe(ground.level_id);
  expect(issue.object_ids.length).toBe(1);
  // Sans objet : le bon niveau, l'endroit cadré.
  const bare = issues.find((i) => !i.object_ids.length);
  expect(bare.level_id).toBe(ground.level_id);
  expect(bare.missing_guids).toEqual([]);
  await row.filter({ hasText: "Rien ici" }).locator("[data-issue-go]").click();
  await expect.poll(async () => Math.round((await exec(page, "view.get", { view_id: "plan" })).center[0] / 100)).toBe(-50);
  await page.screenshot({ path: test.info().outputPath("repere.png") });
  await first.locator("[data-issue-go]").click();
  await expect.poll(async () => (await exec(page, "selection.get")).object_ids).toEqual(issue.object_ids);
});
