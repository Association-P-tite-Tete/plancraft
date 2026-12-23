// S24.15 : panneau Terrain dans le navigateur. Le cadastre répond par les réponses enregistrées
// de S20.2 : aucun appel au vrai service.
import { test, expect } from "@playwright/test";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";

const DIR = new URL("../../../crates/plancraft-commands/tests/fixtures/cadastre/", import.meta.url);
const INDEX = JSON.parse(readFileSync(new URL("index.json", DIR), "utf8"));
const SERVICE = "https://data.geopf.fr";

/** Service simulé en cours, arrêté après chaque essai. */
let server = null;
test.afterEach(() => {
  server?.closeAllConnections();
  server?.close();
  server = null;
});

/** Sert les réponses enregistrées ; `gate` retient les réponses, `offline` coupe la connexion,
 *  `status` répond par ce code. Playwright n'intercepte les requêtes d'un worker que dans
 *  Chromium : ailleurs, l'essai interrogerait le vrai service. Un petit serveur local répond donc,
 *  et le worker lui adresse ses requêtes. */
async function cadastre(context, { gate = null, offline = false, status = null } = {}) {
  const urls = [];
  const cors = { "access-control-allow-origin": "*" };
  server = createServer(async (req, res) => {
    const url = `${SERVICE}${req.url}`;
    urls.push(url);
    if (offline) return req.socket.destroy();
    if (status) return res.writeHead(status, cors).end();
    if (gate) await gate;
    const wanted = decodeURIComponent(url);
    const file = Object.entries(INDEX).find(([u]) => decodeURIComponent(u) === wanted)?.[1];
    if (!file) return res.writeHead(404, cors).end();
    res.writeHead(200, cors).end(readFileSync(new URL(file, DIR)));
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const local = `http://127.0.0.1:${server.address().port}`;
  await context.addInitScript(
    ([service, local]) => {
      const script = (text) => URL.createObjectURL(new Blob([text], { type: "text/javascript" }));
      const redirect = script(`const open = XMLHttpRequest.prototype.open;
        XMLHttpRequest.prototype.open = function (method, url, ...rest) {
          return open.call(this, method, String(url).replace(${JSON.stringify(service)}, ${JSON.stringify(local)}), ...rest);
        };`);
      const Native = window.Worker;
      window.Worker = class extends Native {
        constructor(url, options) {
          const real = JSON.stringify(new URL(url, location.href).href);
          super(script(`import ${JSON.stringify(redirect)}; import ${real};`), options);
        }
      };
    },
    [SERVICE, local],
  );
  return urls;
}

async function start(page) {
  page.on("pageerror", (e) => console.log("erreur de la page :", e.message));
  await page.goto("./");
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  await page.locator("[data-file=new]").click();
  await page.evaluate(() => window.plancraft.backend.call("ui_call", { command: "ui.layout.set", args: { slots: { left: [], right: ["site"], bottom: [] } } }));
  await expect(page.locator("[data-site-panel]")).toBeVisible();
}

test("REQ-01, REQ-02, REQ-04, REQ-07 : adresse, parcelle importée, plan de masse", async ({ page, context }) => {
  const urls = await cadastre(context);
  await start(page);
  await page.locator("[data-site-query]").fill("1 Place de la Mairie 21240 Talant");
  // Aucune requête avant le clic (S14.2/REQ-04).
  expect(urls).toHaveLength(0);
  await page.locator("[data-site-search]").click();
  await expect(page.locator("[data-site-result]")).toHaveCount(5);
  // La réponse vient bien du service simulé, pas du vrai.
  expect(urls.length).toBeGreaterThan(0);
  // La parcelle enregistrée se cherche par sa référence.
  await page.locator("[data-site-query]").fill("21617000BE0312");
  await page.locator("[data-site-search]").click();
  await expect(page.locator("[data-site-result]")).toHaveCount(1);
  await page.locator("[data-site-result]").click();
  await expect(page.locator("[data-site-reference]")).toHaveText("21617000BE0312");
  await expect(page.locator("[data-site-area]")).toHaveText("740 m²");
  await page.locator("[data-site-plan]").click();
  await expect(page.locator("[data-view-tab]")).toHaveCount(2);
  // L'étude d'ensoleillement demande le rendu 3D du bureau.
  await expect(page.locator("[data-site-study]")).toHaveCount(0);
});

test("REQ-02 : annuler l'import ne change rien", async ({ page, context }) => {
  let open;
  const urls = await cadastre(context, { gate: new Promise((r) => (open = r)) });
  await start(page);
  await page.locator("[data-site-query]").fill("21617000BE0312");
  await page.locator("[data-site-search]").click();
  await expect(page.locator("[data-site-task]")).toBeVisible();
  await expect.poll(() => urls.length).toBeGreaterThan(0);
  await page.locator("[data-site-cancel]").click();
  await expect(page.locator("[data-site-cancelled]")).toBeVisible();
  await expect(page.locator("[data-site-result]")).toHaveCount(0);
  open();
  // La recherche suivante repart.
  await page.locator("[data-site-search]").click();
  await expect(page.locator("[data-site-result]")).toHaveCount(1);
});

test("REQ-10 : position tapée champ par champ, gardée au survol du plan", async ({ page, context }) => {
  await cadastre(context);
  await start(page);
  const lat = page.locator("[data-site-lat]");
  await lat.fill("43.6");
  await lat.press("Tab");
  for (const x of [500, 560, 620]) await page.mouse.move(x, 400);
  await expect(page.locator("[data-site-lon]")).toBeFocused();
  await expect(lat).toHaveValue("43.6");
  await page.locator("[data-site-lon]").fill("1.44");
  await page.locator("[data-site-lon]").press("Tab");
  const saved = () =>
    page.evaluate(async () => (await window.plancraft.backend.call("ui_call", { command: "site.get", args: {} })).location);
  await expect.poll(saved).toMatchObject({ lat: 43.6, lon: 1.44 });
  // Champ vidé : la valeur enregistrée revient, elle ne passe pas à 0.
  await lat.fill("");
  await lat.press("Tab");
  await expect(lat).toHaveValue("43.6");
  expect(await saved()).toMatchObject({ lat: 43.6, lon: 1.44 });
});

// Texte du panneau comparé plutôt que l'élément cherché : un échec montre ce qui est affiché.
for (const [name, options] of [["réseau coupé", { offline: true }], ["service en panne", { status: 503 }]]) {
  test(`REQ-03 : ${name}, contour à la main proposé`, async ({ page, context }) => {
    const urls = await cadastre(context, options);
    await start(page);
    await page.locator("[data-site-query]").fill("21617000BE0312");
    await page.locator("[data-site-search]").click();
    await expect.poll(() => urls.length).toBeGreaterThan(0);
    await expect(page.locator("[data-site-panel]")).toContainText("Dessiner le contour", { timeout: 40_000 });
    await expect(page.locator("[data-site-manual]")).toBeVisible();
  });
}
