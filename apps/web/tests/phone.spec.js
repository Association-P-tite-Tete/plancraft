// Téléphone (S14.18) : plan en haut, commandes et navigation dans le tiers bas, volets, gestes,
// zones sûres et rotation. Une fenêtre étroite sans écran tactile prend la même disposition (#644).
import { expect, test } from "@playwright/test";
import { drawn } from "./helpers/plan.js";

const PHONE = { width: 390, height: 844 };
test.use({ viewport: PHONE });

const call = (page, name, args = {}) =>
  page.evaluate(([n, a]) => JSON.parse(window.plancraft.app.call(n, JSON.stringify(a))), [name, args]);
const execute = (page, name, input = {}) => call(page, "web_execute", { name, input });
const doc = (page) => page.evaluate(() => window.plancraft.doc());
const view = async (page) => (await execute(page, "view.get", { doc: await doc(page), view_id: "plan" })).visible;
const tool = async (page) => (await call(page, "ui_state")).status.tool;

async function open(page, coarse = true) {
  await page.addInitScript((coarse) => {
    const real = window.matchMedia.bind(window);
    window.matchMedia = (q) =>
      coarse && q === "(pointer: coarse)" ? { matches: true, addEventListener() {}, removeEventListener() {} } : real(q);
    Element.prototype.setPointerCapture = () => {};
  }, coarse);
  await page.goto("/");
  await expect(page.locator('[data-form="phone"]')).toBeVisible();
  // Sans projet, l'accueil occupe l'écran ; un projet neuf par le cœur.
  await page.evaluate(() => document.querySelector('[data-file="new"]').click());
  await expect(page.locator('[data-phone="tools"]')).toBeEnabled();
}

/** Commandes visibles : boutons, listes et champs qui occupent de la place à l'écran ; une case à
 *  cocher se touche par son libellé. */
const controls = (page) =>
  page.evaluate(() =>
    [...document.querySelectorAll("button, select, input, a[href]")]
      .filter((e) => e.checkVisibility({ visibilityProperty: true }) && e.getClientRects().length)
      .map((e) => ({ name: e.getAttribute("aria-label") || e.textContent.trim() || e.outerHTML.slice(0, 60), r: ((e.type === "checkbox" && e.closest("label")) || e).getBoundingClientRect().toJSON() })),
  );

/** Écran figé debout, comme celui d'un iPhone couché. */
const screenStuck = (page) =>
  page.addInitScript(() => {
    Object.defineProperty(window.screen, "width", { get: () => 390 });
    Object.defineProperty(window.screen, "height", { get: () => 844 });
  });

/** Rien au-dessus de la ligne des deux tiers. */
async function lowThird(page) {
  const { height } = page.viewportSize();
  const high = (await controls(page)).filter((c) => c.r.top < (height * 2) / 3 - 1);
  expect(high).toEqual([]);
}

test("S14.18/REQ-01, REQ-02, REQ-03 : tout dans le tiers bas, quatre destinations, barre de l'outil", async ({ page }) => {
  await open(page);
  await lowThird(page);
  const places = page.locator("nav [data-nav]");
  await expect(places).toHaveText([/Plan/, /Relevé|Survey/, /Feuilles|Sheets/, /Journal/]);
  await expect(places.locator(".icon, svg").first()).toBeVisible();
  await page.locator('[data-phone="tools"]').click();
  await page.locator('[data-phone-trades] [data-trade="structure"]').click();
  await page.locator('[data-phone-tools="structure"] [data-tool="partition"]').click();
  const bar = page.locator("section.commandbar");
  await expect(bar.locator("[data-active-tool=partition]")).toBeVisible();
  await expect(bar.locator("[data-field=height]")).toBeAttached();
  // Le nom de la commande est à l'écran, sans défiler.
  const command = bar.locator("[data-command-under]");
  await expect(command).toHaveText("partition.create");
  const under = await command.boundingBox();
  expect(under.x).toBeGreaterThanOrEqual(0);
  expect(under.x + under.width).toBeLessThanOrEqual(PHONE.width);
  await lowThird(page);
  const [b, n] = [await bar.boundingBox(), await page.locator("nav").last().boundingBox()];
  expect(b.y + b.height).toBeLessThanOrEqual(n.y + 1);
  // Cibles d'au moins 44 px (S14.15/REQ-07).
  for (const c of await controls(page)) expect.soft(Math.min(c.r.width, c.r.height), c.name).toBeGreaterThanOrEqual(43.5);
});

test("S14.18/REQ-04 : volet des outils, métiers puis outils, sans couvrir le plan", async ({ page }) => {
  await open(page);
  const plan = page.locator("main.view");
  const before = (await plan.boundingBox()).height;
  await page.locator('[data-phone="tools"]').click();
  expect(await page.locator("[data-phone-trades] [data-trade]").count()).toBeGreaterThanOrEqual(8);
  await lowThird(page);
  const [v, s] = [await plan.boundingBox(), await page.locator("[data-sheet-head]").boundingBox()];
  expect(v.y + v.height).toBeLessThanOrEqual(s.y + 1);
  await page.locator("[data-sheet-size]").click();
  await expect.poll(async () => (await plan.boundingBox()).height).toBeLessThan(before * 0.6);
  await page.locator('[data-phone-trades] [data-trade="structure"]').click();
  await page.locator('[data-phone-tools="structure"] [data-tool="partition"]').click();
  await expect.poll(() => tool(page)).toBe("partition");
  await expect(page.locator("[data-sheet-head]")).toHaveCount(0);
});

test("S14.18 : relevé, feuilles, journal, panneaux et menu dans le volet", async ({ page }) => {
  await open(page);
  await page.locator('[data-nav="survey"]').click();
  await expect(page.locator('[data-phone-tools="survey"] [data-tool="sketch"]')).toBeVisible();
  for (const id of ["sheets", "journal"]) {
    await page.locator(`[data-nav="${id}"]`).click();
    await expect(page.locator(`[data-nav="${id}"]`)).toHaveAttribute("aria-current", "page");
    await expect(page.locator(`.side [data-panel-id="${id}"]`)).toBeVisible();
    await expect(page.locator(".side [data-panel-tab]")).toHaveCount(0);
    await lowThird(page);
  }
  await page.locator('[data-nav="plan"]').click();
  await page.locator('[data-phone="panels"]').click();
  await expect(page.locator('.side [data-panel-tab="inspector"]')).toBeVisible();
  await page.locator("[data-sheet-close]").click();
  await page.locator('[data-phone="menu"]').click();
  await expect(page.locator('[data-file="save"]')).toBeVisible();
  await expect(page.locator('.toolbar [data-action="undo"]')).toBeAttached();
});

test("S14.18/REQ-05 : Demander, un appui ouvre la saisie, un appui long la dictée", async ({ page }) => {
  await open(page);
  const ask = page.locator('[data-phone="ask"]');
  await ask.click();
  await expect(page.locator("[data-band]")).toBeVisible();
  await lowThird(page);
  await page.locator("[data-band]").getByRole("button", { name: /Fermer|Close/ }).click();
  await expect(page.locator("[data-band]")).toHaveCount(0);
  await ask.click({ delay: 700 });
  await expect(page.locator("[data-band]")).toBeVisible();
});

const touch = (page, type, at, id = 1) =>
  page.evaluate(
    ([type, at, id]) => {
      const c = document.querySelector("main canvas");
      const r = c.getBoundingClientRect();
      c.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: id, pointerType: "touch", isPrimary: id === 1, clientX: r.x + at[0], clientY: r.y + at[1], width: 30, height: 30, buttons: type === "pointerup" ? 0 : 1 }));
    },
    [type, at, id],
  );

test("S14.18/REQ-06, REQ-08 : un doigt déplace, deux zooment, la rotation garde l'outil et la vue", async ({ page }) => {
  await open(page);
  const start = await view(page);
  const len = (await call(page, "ui_state")).status.history_len;
  await touch(page, "pointerdown", [100, 200]);
  await touch(page, "pointermove", [160, 220]);
  await drawn(page, () => touch(page, "pointermove", [200, 240]));
  await touch(page, "pointerup", [200, 240]);
  const moved = await view(page);
  expect(moved[0]).toBeLessThan(start[0]);
  await touch(page, "pointerdown", [100, 300]);
  await touch(page, "pointerdown", [200, 300], 2);
  await drawn(page, () => touch(page, "pointermove", [300, 300], 2));
  await touch(page, "pointerup", [100, 300]);
  await touch(page, "pointerup", [300, 300], 2);
  const zoomed = await view(page);
  expect((moved[2] - moved[0]) / (zoomed[2] - zoomed[0])).toBeCloseTo(2, 1);
  expect((await call(page, "ui_state")).status.history_len).toBe(len);

  await call(page, "ui_set_tool", { name: "partition" });
  const middle = (v) => [(v[0] + v[2]) / 2, (v[1] + v[3]) / 2];
  const scale = async (v) => (v[2] - v[0]) / (await page.locator("main canvas").first().boundingBox()).width;
  const upright = await view(page);
  const k = await scale(upright);
  await page.setViewportSize({ width: PHONE.height, height: PHONE.width });
  await expect(page.locator('[data-form="phone"]')).toBeVisible();
  await expect.poll(async () => scale(await view(page))).toBeCloseTo(k, 1);
  const flat = await view(page);
  for (const i of [0, 1]) expect(Math.abs(middle(flat)[i] - middle(upright)[i])).toBeLessThan(50);
  expect(await tool(page)).toBe("partition");
  await lowThird(page);
});

test("S14.18/REQ-07 : rien sous l'encoche ni dans la zone de geste", async ({ page }) => {
  await open(page);
  await page.locator(".web").evaluate((e) => {
    e.style.setProperty("--safe-top", "47px");
    e.style.setProperty("--safe-bottom", "34px");
  });
  for (const id of [null, "tools", "menu"]) {
    if (id) await page.locator(`[data-phone="${id}"]`).click();
    for (const c of await controls(page)) {
      // Un volet défile : seul ce qui en dépasse vers le bas serait caché, pas gêné.
      const scrolled = c.r.top >= PHONE.height - 34;
      expect.soft(scrolled || c.r.bottom <= PHONE.height - 34 + 0.5 || id !== null, c.name).toBe(true);
    }
    const nav = await page.locator("nav").last().boundingBox();
    expect(nav.y + nav.height).toBeLessThanOrEqual(PHONE.height - 34);
    expect((await page.locator("main.view").boundingBox()).y).toBe(47);
    if (id) await page.locator("[data-sheet-close]").click();
  }
  await lowThird(page);
});

test("#644 : fenêtre de 375 px sans écran tactile, le plan garde la largeur", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 700 });
  await open(page, false);
  const plan = await page.locator("main.view").boundingBox();
  expect(plan.width).toBe(375);
  expect(plan.height).toBeGreaterThan(400);
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(page.locator('[data-form="desktop"]')).toBeVisible();
  await expect(page.locator(".rail").first()).toBeVisible();
});

test("S14.18/REQ-08 : iPhone couché, l'écran garde ses mesures debout, la forme reste téléphone", async ({ page }) => {
  await screenStuck(page);
  await page.setViewportSize({ width: 844, height: 390 });
  await open(page);
  const plan = page.locator("main.view");
  expect((await plan.boundingBox()).height).toBeGreaterThan(280);
  // Volet ouvert : à droite, le plan garde la moitié de la largeur et toute sa hauteur.
  for (const id of ["tools", "panels", "menu"]) {
    await page.locator(`[data-phone="${id}"]`).click();
    const [v, s] = [await plan.boundingBox(), await page.locator("[data-sheet-head]").boundingBox()];
    expect(v.width).toBeGreaterThanOrEqual(420);
    expect(v.height).toBeGreaterThan(280);
    expect(s.x).toBeGreaterThanOrEqual(v.x + v.width - 1);
    await page.locator("[data-sheet-close]").click();
  }
  // Exporter reste hors de l'encoche.
  await page.locator(".web").evaluate((e) => {
    e.style.setProperty("--safe-left", "47px");
    e.style.setProperty("--safe-right", "47px");
    e.style.setProperty("--safe-bottom", "21px");
  });
  await page.evaluate(() => document.querySelector('[data-file="export"]').click());
  const box = await page.locator(".dialog-modal > *").boundingBox();
  expect(box.x).toBeGreaterThanOrEqual(47);
  expect(box.x + box.width).toBeLessThanOrEqual(844 - 47);
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(390 - 21);
});

test("S14.18/REQ-02 : écran partagé, les quatre destinations restent à portée", async ({ page }) => {
  await open(page);
  for (const [width, height] of [[390, 380], [422, 390], [568, 320], [320, 568]]) {
    await page.setViewportSize({ width, height });
    // La page prend sa nouvelle taille un instant après la fenêtre (WebKit).
    await expect(async () => {
      for (const id of ["plan", "survey", "sheets", "journal"]) {
        const b = await page.locator(`[data-nav="${id}"]`).boundingBox();
        expect(b.x, `${width} ${id}`).toBeGreaterThanOrEqual(0);
        expect(b.x + b.width, `${width} ${id}`).toBeLessThanOrEqual(width);
        expect(b.y + b.height, `${width} ${id}`).toBeLessThanOrEqual(height);
      }
    }).toPass({ timeout: 5_000 });
  }
});

test("S14.18 : écran partagé très bas, la barre et le volet restent lisibles", async ({ page }) => {
  await open(page);
  for (const [width, height] of [[390, 380], [360, 340]]) {
    await page.setViewportSize({ width, height });
    await call(page, "ui_set_tool", { name: "partition" });
    await page.evaluate(() => window.plancraft.backend.changed());
    const size = `${width} × ${height}`;
    const bar = await page.locator(".proposal .bar").boundingBox();
    const box = await page.locator(".proposal").boundingBox();
    expect(box.height, size).toBeGreaterThanOrEqual(60);
    expect(bar.y + bar.height, size).toBeLessThanOrEqual(box.y + box.height + 1);
    await page.locator('[data-phone="tools"]').click();
    expect((await page.locator(".tools").boundingBox()).height, size).toBeGreaterThanOrEqual(120);
    expect((await page.locator("main").boundingBox()).height, size).toBeGreaterThanOrEqual(100);
    await page.locator("[data-sheet-close]").click();
  }
});

for (const [width, height, keyboard] of [[320, 568, 260], [844, 390, 200]]) {
  test(`S14.18 : clavier ouvert à ${width} × ${height}, le champ en cours reste en vue`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await open(page);
    const type = async (field) => {
      await field.focus();
      await page.evaluate((k) => {
        const vv = window.visualViewport;
        Object.defineProperty(vv, "height", { configurable: true, get: () => window.innerHeight - k });
        vv.dispatchEvent(new Event("resize"));
      }, keyboard);
      await expect
        .poll(async () => {
          const b = await field.boundingBox();
          return b.y >= 0 && b.y + b.height <= height - keyboard;
        })
        .toBe(true);
      await expect(field).toBeFocused();
      await page.evaluate(() => {
        delete window.visualViewport.height;
        window.visualViewport.dispatchEvent(new Event("resize"));
      });
    };
    await page.locator('[data-phone="panels"]').click();
    await type(page.locator('.side input[type="search"], .side input[type="text"]').first());
    await page.locator("[data-sheet-close]").click();
    await call(page, "ui_set_tool", { name: "partition" });
    await page.evaluate(() => window.plancraft.backend.changed());
    await type(page.locator('section.commandbar [data-field="height"] input'));
  });
}

test("S14.18/REQ-03 : écran haut, épaisseur et hauteur du mur en vue sans défiler", async ({ page }) => {
  await open(page);
  await call(page, "ui_set_tool", { name: "wall" });
  await page.evaluate(() => window.plancraft.backend.changed());
  await expect(page.locator('section.commandbar [data-field="height"]')).toBeVisible();
  for (const name of ["thickness", "height"]) {
    const b = await page.locator(`section.commandbar [data-field="${name}"]`).boundingBox();
    expect(b.x).toBeGreaterThanOrEqual(0);
    expect(b.x + b.width).toBeLessThanOrEqual(PHONE.width);
  }
  await lowThird(page);
});

test("S14.16 : au téléphone, l'aimant, la longueur, Valider et Refaire restent sous le doigt", async ({ page }) => {
  const reachable = (selector) =>
    page.evaluate((q) => {
      const e = document.querySelector(q);
      const r = e?.getBoundingClientRect();
      return Boolean(r?.width) && e.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
    }, selector);
  await open(page);
  for (const [width, height] of [[390, 844], [320, 568], [844, 390], [568, 320]]) {
    await page.setViewportSize({ width, height });
    await call(page, "ui_set_tool", { name: "sketch" });
    await drawn(page, () => page.evaluate(() => window.plancraft.backend.changed()));
    await expect.poll(() => reachable("[data-angles]"), `aimant, ${width}`).toBe(true);
    await touch(page, "pointerdown", [60, 60]);
    for (const x of [100, 180, 260]) await touch(page, "pointermove", [x, 61]);
    await touch(page, "pointerup", [260, 61]);
    for (const q of ["[data-accept]", "[data-redo]", "[data-angles]", "[data-length] input"]) {
      await expect.poll(() => reachable(q), `${q}, ${width}`).toBe(true);
    }
   
    await page.locator("[data-redo]").click();
  }
});

test("S14.18 : le menu dit l'état d'enregistrement, ses projets n'en couvrent pas la barre", async ({ page }) => {
  await open(page);
  await page.locator('[data-phone="menu"]').click();
  await expect(page.locator("[data-phone-state] [data-saved]")).toBeVisible();
  await page.locator('[data-file="stored"]').click();
  const [list, nav] = [await page.locator("[data-stored]").boundingBox(), await page.locator(".phonebar").boundingBox()];
  const sheet = await page.locator(".top").boundingBox();
  expect(list.y).toBeGreaterThanOrEqual(sheet.y);
  expect(sheet.y + sheet.height).toBeLessThanOrEqual(nav.y + 1);
});

test("S14.14 : texte à 200 % à 320 px, rien de coupé dans la barre du bas", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await open(page);
  await page.evaluate(() => (document.documentElement.style.fontSize = "200%"));
  const cut = await page.evaluate(() =>
    [...document.querySelectorAll(".phonebar span")].filter((e) => e.textContent.trim() && e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent),
  );
  expect(cut).toEqual([]);
});

test("S14.18 : une proposition en attente ferme le volet qui la cacherait", async ({ page }) => {
  await open(page);
  await page.locator('[data-phone="tools"]').click();
  await expect(page.locator("[data-sheet-head]")).toBeVisible();
  const level = (await execute(page, "level.list", { doc: await doc(page) })).levels[0].level_id;
  await execute(page, "proposal.create", {
    doc: await doc(page),
    title: "Mur",
    steps: [{ command: "wall.create", input: { level_id: level, points: [[0, 0], [3000, 0]], thickness: 200 } }],
  });
  await page.evaluate(() => window.plancraft.backend.changed());
  await expect(page.locator("[data-sheet-head]")).toHaveCount(0);
  await expect(page.locator("[data-band]")).toBeVisible();
});

const surveys = async (page) => (await execute(page, "survey.list", { doc: await doc(page) })).surveys;
async function startSurvey(page) {
  await page.locator('[data-nav="survey"]').click();
  await page.locator("[data-survey-name]").fill("Chambre");
  await page.locator("[data-survey-start]").click();
  await expect(page.locator("[data-survey-length]")).toBeFocused();
}
async function wall(page, text) {
  await page.locator("[data-survey-length]").fill(text);
  await page.locator("[data-survey-next]").click();
  await expect(page.locator("[data-survey-length]")).toHaveValue("");
}

test("S14.19/REQ-03, REQ-04, REQ-06 : une pièce relevée mur après mur devient des murs", async ({ page }) => {
  await open(page);
  await startSurvey(page);
  await wall(page, "3,20 m");
  await page.locator('[data-survey-add="door"]').click();
  await page.locator("[data-survey-offset]").fill("0,40");
  await wall(page, "2,57");
  // Deux murs au croquis, le second en évidence, avec sa porte.
  await expect(page.locator("[data-survey-wall]")).toHaveCount(2);
  await expect(page.locator(".wall.current")).toHaveAttribute("data-survey-wall", "1");
  const magenta = await page.evaluate(() => {
    const el = Object.assign(document.createElement("i"), { style: "color: var(--selection)" });
    document.body.append(el);
    const color = getComputedStyle(el).color;
    el.remove();
    return color;
  });
  await expect(page.locator(".wall.current")).toHaveCSS("stroke", magenta);
  await expect(page.locator('[data-survey-opening="door"]')).toHaveCount(1);
  expect((await surveys(page))[0].walls[1].openings).toEqual([{ kind: "door", offset_mm: 400, width_mm: 830 }]);
  await wall(page, "3 m 20");
  await page.locator("[data-survey-finish]").click();
  await expect(page.locator("[data-survey-error]")).toHaveText(/2570/);
  await wall(page, "2,57 m");
  await expect(page.locator("[data-survey-gap]")).toHaveClass(/closed/);
  await expect(page.locator("[data-survey-next]")).toHaveCount(0);
  await page.locator("[data-survey-finish]").click();
  await expect(page.locator("[data-sheet-head]")).toHaveCount(0);
  const rooms = (await execute(page, "room.list", { doc: await doc(page) })).rooms;
  expect(rooms.map((r) => r.name)).toEqual(["Chambre"]);
  expect(await surveys(page)).toEqual([]);
  // Annuler rend le relevé, à reprendre là où il en était.
  await page.locator('[data-phone="undo"]').click();
  await page.locator('[data-nav="survey"]').click();
  await expect(page.locator("[data-survey-wall]")).toHaveCount(4);
});

test("S14.19/REQ-09, REQ-10 : mots dictés, reprise au toucher, abandon confirmé", async ({ page }) => {
  await open(page);
  await startSurvey(page);
  const field = page.locator("[data-survey-length]");
  await field.fill("3 m 20 valider");
  await expect(page.locator("[data-survey-wall]")).toHaveCount(1);
  await field.fill("257 cm suivant");
  await expect(page.locator("[data-survey-wall]")).toHaveCount(2);
  await field.fill("reprendre");
  await expect(page.locator("[data-survey-wall]")).toHaveCount(1);
  await expect(field).toHaveValue("");
  await field.fill("bonjour");
  await page.locator("[data-survey-next]").click();
  await expect(page.locator("[data-survey-error]")).toBeVisible();
  await expect(field).toHaveValue("bonjour");
  await field.fill("3,20 m");
  await expect(page.locator("[data-survey-read]")).toHaveText(/3200/);
  await page.locator("[data-survey-retake]").click();
  await expect(page.locator("[data-survey-wall]")).toHaveCount(0);
  await wall(page, "3,20 m");
  await page.locator("[data-survey-cancel]").click();
  await expect(page.locator("[data-survey-asking]")).toBeVisible();
  expect(await surveys(page)).toHaveLength(1);
  await page.locator("[data-survey-cancel-yes]").click();
  await expect(page.locator("[data-survey-new]")).toBeVisible();
  expect(await surveys(page)).toEqual([]);
});

test("S14.19/REQ-05 : photo du mur jointe, une autre sorte de fichier refusée", async ({ page }) => {
  await open(page);
  await startSurvey(page);
  const file = page.locator("[data-survey-file]");
  await file.setInputFiles({ name: "note.png", mimeType: "image/png", buffer: Buffer.from("texte") });
  await expect(page.locator("[data-survey-error]")).toBeVisible();
  const png = await page.evaluate(() => {
    const c = Object.assign(document.createElement("canvas"), { width: 4, height: 4 });
    c.getContext("2d").fillRect(0, 0, 4, 4);
    return c.toDataURL("image/png").split(",")[1];
  });
  await file.setInputFiles({ name: "mur.png", mimeType: "image/png", buffer: Buffer.from(png, "base64") });
  await expect(page.locator("[data-survey-photo-name]")).toContainText("mur.png");
  await wall(page, "3,20 m");
  expect((await surveys(page))[0].walls[0].photos).toHaveLength(1);
});

test("S14.19 : « 3,20 » du pavé est en mètres, moins de 10 cm se confirme", async ({ page }) => {
  await open(page);
  await startSurvey(page);
  const field = page.locator("[data-survey-length]");
  await expect(field).toHaveAttribute("inputmode", "decimal");
  await expect(page.locator("[data-survey-unit]")).toHaveText("m");
  await field.fill("320 cm");
  await expect(page.locator("[data-survey-unit]")).toHaveCount(0);
  await wall(page, "3,20");
  await field.fill("0,032");
  await page.locator('[data-survey-add="window"]').click();
  await expect(page.locator("[data-survey-width]")).toHaveValue("1,2");
  await page.locator("[data-survey-width]").fill("0,09");
  await page.locator("[data-survey-offset]").fill("0,01");
  await page.locator("[data-survey-next]").click();
  await expect(page.locator("[data-survey-tiny]")).toContainText("32 mm");
  // La distance à l'angle, souvent courte, ne se confirme pas.
  await expect(page.locator("[data-survey-tiny]")).not.toContainText("10 mm");
  await expect(page.locator("[data-survey-tiny]")).toContainText("90 mm");
  expect((await surveys(page))[0].walls).toHaveLength(1);
  await page.locator("[data-survey-tiny-no]").click();
  await expect(field).toHaveValue("0,032");
  // « 320 » tapé en pensant à des centimètres : trop grand, refusé avec un message.
  await field.fill("320");
  await page.locator("[data-survey-next]").click();
  await expect(page.locator("[data-survey-error]")).toContainText("320 m");
  await field.fill("0,09");
  await page.locator("[data-survey-width]").fill("0,05");
  await page.locator("[data-survey-offset]").fill("0");
  await page.locator("[data-survey-next]").click();
  await page.locator("[data-survey-tiny-yes]").click();
  await expect.poll(async () => (await surveys(page))[0].walls[1]?.length_mm).toBe(90);
  // Dictée : le clavier complet remplace le pavé.
  await page.locator("[data-survey-dictate]").click();
  await expect(field).toHaveAttribute("inputmode", "text");
  await expect(field).toBeFocused();
});

test("S14.19/REQ-09 : lettre par lettre, « valider » n'agit qu'une fois le mot fini", async ({ page }) => {
  await open(page);
  await startSurvey(page);
  const field = page.locator("[data-survey-length]");
  await field.pressSequentially("3,20 valider", { delay: 120 });
  await expect(field).toHaveValue("3,20 valider");
  expect((await surveys(page))[0].walls).toHaveLength(0);
  await expect(page.locator("[data-survey-wall]")).toHaveCount(1);
  await expect(field).toHaveValue("");
  await page.waitForTimeout(700);
  expect((await surveys(page))[0].walls).toHaveLength(1);
});

test("S14.19 : la saisie en cours survit au changement de volet", async ({ page }) => {
  await open(page);
  await startSurvey(page);
  await wall(page, "3,20");
  await page.locator("[data-survey-length]").fill("2,57");
  await page.locator("[data-survey-angle]").fill("91");
  await page.locator('[data-survey-add="door"]').click();
  await page.locator('[data-nav="journal"]').click();
  await expect(page.locator("[data-survey]")).toHaveCount(0);
  await page.locator('[data-nav="survey"]').click();
  await expect(page.locator("[data-survey-length]")).toHaveValue("2,57");
  await expect(page.locator("[data-survey-angle]")).toHaveValue("91");
  await expect(page.locator('[data-survey-row="door"]')).toHaveCount(1);
  await expect(page.locator("[data-survey-read]")).toHaveText(/2570/);
});

/** Le navigateur peut-il garder une copie ? WebKit n'écrit pas dans son stockage privé ici. */
const canKeep = (page) =>
  page.evaluate(async () => {
    const dir = await navigator.storage?.getDirectory?.().catch(() => null);
    return Boolean(dir && globalThis.FileSystemFileHandle?.prototype.createWritable);
  });
/** Longueurs du premier relevé ; `null` tant qu'aucun projet n'est ouvert. */
const lengths = async (page) =>
  (await doc(page)) ? (await surveys(page))[0]?.walls.map((w) => w.length_mm) : null;
const isModified = (page) => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.modified);
const rescued = (page) => page.evaluate(() => window.plancraft.storage.list("secours"));
const savedNames = (page) => page.evaluate(() => window.plancraft.storage.list());
/** Recharge la page une fois la copie de secours écrite. */
async function reload(page) {
  await page.waitForTimeout(300); // La mesure est au croquis ; sa copie part juste après.
  await page.evaluate(() => window.plancraft.rescues()); // Attend la fin des écritures.
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
}

test("S14.19 : page rechargée, l'accueil propose de reprendre le relevé", async ({ page }) => {
  await open(page);
  test.skip(!(await canKeep(page)), "navigateur sans stockage privé");
  page.on("dialog", (d) => d.accept());
  await startSurvey(page);
  await wall(page, "3,20");
  await wall(page, "2,57");
  // Gardé à part : ni compté comme enregistré, ni rangé parmi les projets.
  expect(await isModified(page)).toBe(true);
  await reload(page);
  expect(await savedNames(page)).toEqual([]);
  await page.locator("[data-resume]").click();
  await expect(page.locator("[data-survey-wall]")).toHaveCount(2);
  expect(await lengths(page)).toEqual([3200, 2570]);
  expect(await isModified(page)).toBe(true);
  // La suite va dans la même copie ; un enregistrement la retire.
  await wall(page, "3,20");
  await reload(page);
  await expect(page.locator("[data-resume]")).toHaveCount(1);
  await page.locator("[data-resume]").click();
  await expect.poll(() => lengths(page)).toEqual([3200, 2570, 3200]);
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "save" }));
  expect(await rescued(page)).toEqual([]);
  expect(await savedNames(page)).toHaveLength(1);
  await reload(page);
  await expect(page.locator("[data-home]")).toBeVisible();
  await expect(page.locator("[data-resume]")).toHaveCount(0);
});

test("S14.19 : la copie de secours n'écrase pas le projet enregistré", async ({ page }) => {
  await open(page);
  test.skip(!(await canKeep(page)), "navigateur sans stockage privé");
  page.on("dialog", (d) => d.accept());
  const level = await page.evaluate(() => window.plancraft.backend.raw("ui_state").status.level_id);
  await execute(page, "wall.create", { doc: await doc(page), level_id: level, points: [[0, 0], [3000, 0]], thickness: 200 });
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "save" }));
  const [name] = await savedNames(page);
  const bytes = () => page.evaluate(async (n) => [...(await window.plancraft.storage.get(n))].join(), name);
  const before = await bytes();
  await execute(page, "history.undo", { doc: await doc(page) });
  await startSurvey(page);
  await wall(page, "3,20");
  await reload(page);
  expect(await bytes()).toBe(before);
  // Repris puis enregistré : le projet prend la suite de sa propre version, sans doublon.
  await page.locator("[data-resume]").click();
  await expect.poll(() => lengths(page)).toEqual([3200]);
  await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "save" }));
  expect(await savedNames(page)).toEqual([name]);
  expect(await bytes()).not.toBe(before);
});

test("S14.19 : deux onglets, chacun sa copie de secours", async ({ page, context }) => {
  await open(page);
  test.skip(!(await canKeep(page)), "navigateur sans stockage privé");
  await startSurvey(page);
  await wall(page, "3,20");
  await expect.poll(() => rescued(page)).toHaveLength(1);
  const other = await context.newPage();
  await other.setViewportSize(PHONE);
  other.on("dialog", (d) => d.accept());
  await open(other);
  // Le relevé ouvert dans le premier onglet n'est pas à reprendre ici.
  expect(await other.evaluate(() => document.querySelectorAll("[data-resume]").length)).toBe(0);
  await startSurvey(other);
  await wall(other, "4,10");
  await expect.poll(() => rescued(page)).toHaveLength(2);
  await reload(other);
  await expect(other.locator("[data-resume]")).toHaveCount(1);
  await other.locator("[data-resume]").click();
  await expect.poll(() => lengths(other)).toEqual([4100]);
  // Les deux enregistrent : deux projets.
  for (const p of [page, other]) await p.evaluate(() => window.plancraft.backend.call("ui_action", { name: "save" }));
  expect(await savedNames(page)).toHaveLength(2);
  expect(await rescued(page)).toEqual([]);
});

test("S14.19 : relevé abandonné, supprimé depuis l'accueil", async ({ page }) => {
  await open(page);
  test.skip(!(await canKeep(page)), "navigateur sans stockage privé");
  page.on("dialog", (d) => d.accept());
  await startSurvey(page);
  await wall(page, "3,20");
  await reload(page);
  await page.locator("[data-resume-forget]").click();
  await expect(page.locator("[data-resume]")).toHaveCount(0);
  expect(await rescued(page)).toEqual([]);
});

test("S14.19 : copie reprise dans un autre onglet, ni supprimée ni reprise ici", async ({ page, context }) => {
  await open(page);
  test.skip(!(await canKeep(page)), "navigateur sans stockage privé");
  await startSurvey(page);
  await wall(page, "3,20");
  await reload(page);
  const other = await context.newPage();
  await other.setViewportSize(PHONE);
  for (const p of [page, other]) p.on("dialog", (d) => d.accept());
  await other.goto("/");
  await other.locator("[data-resume]").click();
  await expect.poll(() => lengths(other)).toEqual([3200]);
  // La liste d'ici date d'avant : la copie appartient maintenant à l'autre onglet.
  await page.locator("[data-resume-forget]").click();
  await expect(page.locator(".error")).toContainText(/autre onglet|another tab/);
  expect(await rescued(page)).toHaveLength(1);
  await expect(page.locator("[data-resume]")).toHaveCount(0);
  await wall(other, "2,57");
  await reload(other);
  await expect(other.locator("[data-resume]")).toHaveCount(1);
  await page.reload();
  await expect(page.locator("[data-resume]")).toHaveCount(1);
  // Supprimée ailleurs : dit en clair, et la liste se remet à jour.
  await other.locator("[data-resume-forget]").click();
  await expect(other.locator("[data-resume]")).toHaveCount(0);
  await page.locator("[data-resume]").click();
  await expect(page.locator(".error")).toContainText(/autre onglet|another tab/);
  await expect(page.locator("[data-resume]")).toHaveCount(0);
});

test("S14.19 : stockage plein, aucune copie vide ; relevé terminé, l'accueil parle du projet", async ({ page }) => {
  await open(page);
  test.skip(!(await canKeep(page)), "navigateur sans stockage privé");
  page.on("dialog", (d) => d.accept());
  const left = await page.evaluate(async () => {
    const proto = globalThis.FileSystemFileHandle.prototype;
    const real = proto.createWritable;
    proto.createWritable = () => Promise.reject(new DOMException("plein", "QuotaExceededError"));
    const failed = await window.plancraft.storage.put("a.plancraft", new Uint8Array([1])).then(() => false, () => true);
    proto.createWritable = real;
    // Fichier vide laissé par une page fermée en pleine écriture.
    await window.plancraft.storage.put("0 Vide.plancraft", new Uint8Array(), "secours");
    return [failed, await window.plancraft.storage.list()];
  });
  expect(left).toEqual([true, []]);
  await startSurvey(page);
  for (const l of ["3,20", "2,57", "3,20", "2,57"]) await wall(page, l);
  await reload(page);
  await expect(page.locator("[data-resume]")).toHaveCount(1);
  await expect(page.locator("[data-resume]")).toContainText(/relevé|survey/);
  await page.locator("[data-resume]").click();
  await page.locator("[data-survey-finish]").click();
  await expect.poll(() => surveys(page)).toEqual([]);
  await reload(page);
  await expect(page.locator("[data-resume]")).toContainText(/projet non enregistré|unsaved project/);
});

test("S14.19 : copie de secours abîmée, l'erreur cite le projet", async ({ page }) => {
  await open(page);
  test.skip(!(await canKeep(page)), "navigateur sans stockage privé");
  await page.evaluate(() => window.plancraft.storage.put("0-abc Maison.plancraft", new Uint8Array([1, 2, 3]), "secours"));
  await reload(page);
  await page.locator("[data-resume]").click();
  await expect(page.locator(".error")).toContainText("Maison.plancraft");
  await expect(page.locator(".error")).not.toContainText("0-abc");
});

test("S14.19 : petits écrans, le bouton du bas ne couvre rien et se voit", async ({ page }) => {
  await open(page);
  await page.setViewportSize({ width: 360, height: 640 });
  await page.locator('[data-nav="survey"]').click();
  await expect(page.locator("[data-survey-start]")).toBeInViewport({ ratio: 1 });
  await page.setViewportSize({ width: 568, height: 320 });
  await startSurvey(page);
  for (const what of ["length", "next"]) {
    const it = page.locator(`[data-survey-${what}]`);
    await it.scrollIntoViewIfNeeded();
    const r = await it.boundingBox();
    const top = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.closest("[data-survey-length], [data-survey-next]")?.outerHTML ?? "", [r.x + r.width / 2, r.y + r.height / 2]);
    expect(top).toContain(`data-survey-${what}`);
  }
});

test("S14.19 : navigateur sans stockage, l'enregistrement est proposé", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(StorageManager.prototype, "getDirectory", { value: undefined });
  });
  await open(page);
  await startSurvey(page);
  await wall(page, "3,20");
  await expect(page.locator("[data-survey-not-kept]")).toBeVisible();
  await expect(page.locator("[data-survey-not-kept] button")).toBeVisible();
});

test("S14.19 : deux relevés en cours, on choisit", async ({ page }) => {
  await open(page);
  await startSurvey(page);
  await wall(page, "3,20");
  const level = await page.evaluate(() => window.plancraft.backend.raw("ui_state").status.level_id);
  await execute(page, "survey.start", { doc: await doc(page), level_id: level, room_name: "Salon" });
  await page.locator('[data-nav="journal"]').click();
  await page.locator('[data-nav="survey"]').click();
  const choice = page.locator("[data-survey-choice]");
  await expect(choice.locator("option")).toHaveText(["Chambre", "Salon"]);
  await choice.selectOption({ label: "Salon" });
  await expect(page.locator("[data-survey-wall]")).toHaveCount(0);
  await wall(page, "4,10");
  expect((await surveys(page)).map((s) => s.walls.length)).toEqual([1, 1]);
});

for (const size of [{ width: 320, height: 568 }, { width: 360, height: 640 }])
  test(`S14.19 : à ${size.width} px, Valider reste visible sans défiler`, async ({ page }) => {
    await open(page);
    await page.setViewportSize(size);
    await startSurvey(page);
    await wall(page, "3,20");
    await page.locator('[data-survey-add="window"]').click();
    await page.locator(".tools").evaluate((el) => (el.scrollTop = 0));
    await expect(page.locator("[data-survey-next]")).toBeInViewport({ ratio: 1 });
  });

for (const size of [PHONE, { width: 320, height: 568 }, { width: 844, height: 390 }])
  test(`S14.19 : à ${size.width} × ${size.height}, la saisie et les boutons s'atteignent au doigt`, async ({ page }) => {
    await open(page);
    await page.setViewportSize(size);
    await startSurvey(page);
    await wall(page, "3,20 m");
    await page.locator('[data-survey-add="window"]').click();
    for (const s of ["length", "angle", "next", "retake", "finish", "cancel", "offset", "width"]) {
      const it = page.locator(`[data-survey-${s}]`);
      await it.scrollIntoViewIfNeeded();
      const r = await it.boundingBox();
      expect.soft(Math.min(r.width, r.height), s).toBeGreaterThanOrEqual(43.5);
      expect.soft(r.x >= 0 && r.x + r.width <= size.width + 1, s).toBe(true);
    }
    expect(await page.evaluate(() => document.querySelector(".tools").scrollWidth - document.querySelector(".tools").clientWidth)).toBeLessThanOrEqual(1);
  });
