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

/** Le service worker télécharge le module wasm à son installation : recharger avant qu'il ait
 * fini fait échouer le chargement sous Chromium (ERR_CACHE_WRITE_FAILURE). */
const cached = (page) =>
  page.evaluate(() =>
    navigator.serviceWorker
      ? Promise.race([navigator.serviceWorker.ready, new Promise((r) => setTimeout(r, 10_000))]).then(() => null)
      : null,
  );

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
  await newProject(page);
  // Mur tracé à la souris dans le canevas, comme sur le bureau.
  await page.locator("[data-tool=wall]").click();
  const view = page.locator("canvas[tabindex]");
  const box = await view.boundingBox();
  await view.click({ position: { x: box.width * 0.25, y: box.height / 2 } });
  await page.mouse.move(box.x + box.width * 0.75, box.y + box.height / 2);
  await view.click({ position: { x: box.width * 0.75, y: box.height / 2 } });
  await page.keyboard.press("Enter");
  await expect(page.locator(".log")).toContainText("Mur créé");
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
  await cached(page);
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  const out = await call(page, "web_execute", { name: "prefs.get", input: { keys: ["units.length"] } });
  expect(out.values["units.length"]).toBe("cm");
});

test("S25.3 REQ-04, REQ-07 : raccourci d'outil et de menu changés dans les Préférences, suivis tout de suite et gardés", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  const active = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.command_bar?.tool);
  await page.keyboard.press("Control+Comma");
  const modal = page.locator("[data-prefs-modal]");
  await modal.locator("[data-prefs-tab=shortcuts]").click();
  const key = (id) => modal.locator(`[data-action="${id}"] [data-keymap-key]`);
  await key("tool:wall").click();
  // Déjà pris : le nom de l'action en place, sous la ligne.
  await page.keyboard.press("p");
  await expect(modal.locator("[data-keymap-refusal]")).toContainText("Porte");
  await key("tool:wall").click();
  await page.keyboard.press("k");
  await expect(key("tool:wall")).toHaveText("K");
  await key("menu:fit").click();
  await page.keyboard.press("Control+u");
  await expect(key("menu:fit")).toHaveText("Ctrl+U");
  await key("tool:door").click();
  await page.keyboard.press("Control+j");
  await expect(key("tool:door")).toHaveText("Ctrl+J");
  // Aide-mémoire : un PDF téléchargé.
  const [pdf] = await Promise.all([page.waitForEvent("download"), modal.locator("[data-keymap-cheatsheet]").click()]);
  expect(pdf.suggestedFilename()).toBe("raccourcis-plancraft.pdf");
  await modal.locator(".close").click();
  await page.locator("canvas").first().click({ position: { x: 200, y: 200 } });
  await page.keyboard.press("k");
  await expect.poll(active).toBe("wall");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+j");
  await expect.poll(active).toBe("door");
  await expect.poll(() => page.evaluate(() => localStorage.getItem("plancraft.preferences"))).toContain('"tool:wall"');
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  const out = await call(page, "web_execute", { name: "keymap.get", input: { actions: ["tool:wall"] } });
  expect(out.actions[0].effective).toBe("K");
});

test("S25.3 : fermer au clavier un projet modifié demande avant", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await page.keyboard.press("Control+Comma");
  const modal = page.locator("[data-prefs-modal]");
  await modal.locator("[data-prefs-tab=shortcuts]").click();
  await expect(modal.locator("[data-keymap-note]")).toBeVisible();
  // Entrées sans effet dans une page : absentes.
  await expect(modal.locator('[data-action="menu:close"]')).toHaveCount(1);
  await expect(modal.locator('[data-action="menu:quit"]')).toHaveCount(0);
  await modal.locator('[data-action="menu:close"] [data-keymap-key]').click();
  await page.keyboard.press("F2");
  await expect(modal.locator('[data-action="menu:close"] [data-keymap-key]')).toHaveText("F2");
  await modal.locator(".close").click();
  await page.evaluate(() => {
    const p = window.plancraft;
    const { active } = p.backend.raw("ui_state").levels;
    return p.backend.call("ui_call", { command: "wall.create", args: { level_id: active, points: [[0, 0], [5000, 0]], thickness: 200 } });
  });
  const asked = [];
  let answer = "dismiss";
  page.on("dialog", (d) => {
    asked.push(d.message());
    return d[answer]();
  });
  await page.keyboard.press("F2");
  await expect.poll(() => asked.length).toBe(1);
  expect(asked[0]).toContain("Nouveau projet");
  await expect(page.locator("[data-project]")).toHaveText("Nouveau projet");
  answer = "accept";
  await page.keyboard.press("F2");
  await expect(page.locator("[data-home]")).toBeVisible();
});

/** Projet « Nouveau projet » modifié : un mur de `length` mm. */
const addWall = (page, length = 5000) =>
  page.evaluate((x) => {
    const p = window.plancraft;
    const { active } = p.backend.raw("ui_state").levels;
    return p.backend.call("ui_call", { command: "wall.create", args: { level_id: active, points: [[0, 0], [x, 0]], thickness: 200 } });
  }, length);
/** Enregistre le projet affiché et rend ses octets, comme un fichier du disque. */
const saved = (page) =>
  page.evaluate(() => {
    const p = window.plancraft;
    p.backend.raw("web_save", { path: "/essai/p.plancraft" });
    return [...p.app.file("/essai/p.plancraft")];
  });
/** Dépose `bytes` sous le nom `name` et attend la fin de l'ouverture. */
const drop = (page, name, bytes) =>
  page.evaluate(([n, b]) => {
    const dt = new DataTransfer();
    dt.items.add(new File([new Uint8Array(b)], n));
    document.querySelector(".web").dispatchEvent(new DragEvent("drop", { dataTransfer: dt, bubbles: true, cancelable: true }));
  }, [name, bytes]);
const saveNow = (page) => page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "save" }));

// Safari n'écrit pas dans le stockage privé de la page : le second projet y demande son propre fichier.
for (const kept of [true, false]) {
  test(`S14.2 : un projet créé ensuite n'écrase pas le fichier choisi${kept ? "" : ", sans stockage privé"}`, async ({ page }) => {
    await start(page);
    await page.locator("[data-file=new]").click();
    await page.evaluate((kept) => {
      if (!kept) {
        navigator.storage.getDirectory = async () => {
          throw new DOMException("indisponible", "SecurityError");
        };
      }
      /** Écritures dans chaque fichier choisi, un nouveau à chaque choix. */
      window.written = [];
      window.showSaveFilePicker = async () => {
        const i = window.written.push(0) - 1;
        return { createWritable: async () => ({ write: async () => window.written[i]++, close: async () => {} }) };
      };
    }, kept);
    const first = () => page.evaluate(() => window.written[0]);
    await page.locator("[data-file=save_as]").click();
    await expect.poll(first).toBe(1);
    await page.locator("[data-file=save]").click();
    await expect.poll(first).toBe(2);
    await page.locator("[data-file=new]").click();
    // Appel direct, pour attendre la fin de l'enregistrement.
    await saveNow(page);
    expect(await first()).toBe(2);
    if (!kept) expect(await page.evaluate(() => window.written)).toEqual([2, 1]);
  });
}

test("S14.2 : deux fichiers du même nom, chacun s'ouvre et s'enregistre à sa place", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await addWall(page);
  const a = await saved(page);
  await page.locator("[data-file=new]").click();
  await addWall(page, 3000);
  await addWall(page, 4000);
  const b = await saved(page);
  await page.evaluate(([a, b]) => {
    window.disk = { a: null, b: null };
    const file = (key, bytes) => ({
      getFile: async () => new File([new Uint8Array(bytes)], "p.plancraft"),
      createWritable: async () => ({ write: async (x) => (window.disk[key] = [...x]), close: async () => {} }),
    });
    const files = [file("a", a), file("b", b)];
    window.showOpenFilePicker = async () => [files.shift()];
  }, [a, b]);
  await page.locator("[data-file=open]").click();
  await expect.poll(() => walls(page)).toBe(1);
  await page.locator("[data-file=open]").click();
  await expect.poll(() => walls(page)).toBe(2);
  await saveNow(page);
  const disk = await page.evaluate(() => [window.disk.a !== null, window.disk.b !== null]);
  expect(disk).toEqual([false, true]);
});

test("S14.2 : fichier abîmé du même nom, le projet affiché reste", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await addWall(page);
  const a = await saved(page);
  await drop(page, "p.plancraft", a);
  await expect(page.locator("[data-project]")).toHaveText("Nouveau projet");
  await addWall(page, 2000);
  await drop(page, "p.plancraft", a.slice(0, a.length / 2));
  await expect(page.locator("[data-drop-error]")).toHaveCount(1);
  expect(await walls(page)).toBe(2);
});

test("S14.2 : deux « Nouveau projet » gardent chacun leur copie", async ({ page, browserName }) => {
  test.skip(browserName === "webkit", "WebKit n'écrit pas dans son stockage privé sous Playwright");
  await start(page);
  await page.locator("[data-file=new]").click();
  await addWall(page);
  await saveNow(page);
  await page.locator("[data-file=new]").click();
  await addWall(page, 3000);
  await addWall(page, 4000);
  await saveNow(page);
  await saveNow(page);
  const list = () => page.evaluate(() => window.plancraft.storage.list());
  expect((await list()).sort()).toEqual(["Nouveau projet (2).plancraft", "Nouveau projet.plancraft"]);
  // Chacun rouvert, enregistré de nouveau : toujours deux copies, au bon contenu.
  for (const [name, count] of [["Nouveau projet.plancraft", 1], ["Nouveau projet (2).plancraft", 2]]) {
    await page.locator("[data-file=stored]").click();
    await page.locator(`[data-stored-project="${name}"]`).click();
    await expect.poll(() => walls(page)).toBe(count);
    await saveNow(page);
    expect(await list()).toHaveLength(2);
  }
});

test("projet gardé dans le navigateur : supprimé après confirmation, resté ouvert à enregistrer", async ({ page, browserName }) => {
  test.skip(browserName === "webkit", "WebKit sous Playwright n'écrit pas dans son stockage privé");
  await start(page);
  for (const x of [1000, 2000]) {
    await page.locator("[data-file=new]").click();
    await addWall(page, x);
    await saveNow(page);
  }
  const list = () => page.evaluate(() => window.plancraft.storage.list());
  const modified = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.modified);
  const [other, shown] = ["Nouveau projet.plancraft", "Nouveau projet (2).plancraft"];
  await page.locator("[data-file=stored]").click();
  // Refusé : rien ne part. Accepté : seulement celui-là.
  page.once("dialog", (d) => d.dismiss());
  await page.locator(`[data-stored-delete="${other}"]`).click();
  expect(await list()).toHaveLength(2);
  const asked = page.waitForEvent("dialog");
  const click = page.locator(`[data-stored-delete="${other}"]`).click();
  const dialog = await asked;
  expect(dialog.message()).toContain("Nouveau projet");
  await dialog.accept();
  await click;
  await expect(page.locator("[data-stored-project]")).toHaveCount(1);
  expect(await list()).toEqual([shown]);
  expect(await modified()).toBe(false);
  // Celui qui est affiché : il reste ouvert, à enregistrer, et « Enregistrer » le remet.
  page.once("dialog", (d) => d.accept());
  await page.locator(`[data-stored-delete="${shown}"]`).click();
  await expect.poll(list).toEqual([]);
  expect(await walls(page)).toBe(1);
  expect(await modified()).toBe(true);
  await saveNow(page);
  expect(await list()).toEqual([shown]);
});

test("projet supprimé dans un autre onglet : l'onglet où il est ouvert le dit et le garde", async ({ page, context, browserName }) => {
  test.skip(browserName === "webkit", "WebKit sous Playwright n'écrit pas dans son stockage privé");
  await start(page);
  await page.locator("[data-file=new]").click();
  await addWall(page, 1000);
  await saveNow(page);
  const name = "Nouveau projet.plancraft";
  const other = await context.newPage();
  await start(other);
  await other.locator("[data-file=stored]").click();
  other.once("dialog", (d) => d.accept());
  await other.locator(`[data-stored-delete="${name}"]`).click();
  await expect(page.locator(".error")).toContainText("Nouveau projet");
  expect(await walls(page)).toBe(1);
  expect(await page.evaluate(() => window.plancraft.backend.raw("ui_state").status.modified)).toBe(true);
  // L'onglet qui a supprimé n'affiche pas ce projet : rien à lui dire.
  await expect(other.locator(".error")).toHaveCount(0);
  await saveNow(page);
  expect(await page.evaluate(() => window.plancraft.storage.list())).toEqual([name]);
});

test("S14.2 : ouvrir, déposer ou recharger demande avant de quitter un projet modifié", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await addWall(page);
  const a = await saved(page);
  await addWall(page, 3000);
  const doc = () => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.doc);
  const before = await doc();
  const asked = [];
  page.on("dialog", (d) => {
    asked.push(d.type());
    return d.dismiss();
  });
  // Extension trompeuse : le contenu décide.
  for (const name of ["p.plancraft", "projet.zip"]) {
    const n = asked.length;
    await drop(page, name, a);
    await expect.poll(() => asked.length).toBe(n + 1);
    expect(asked.at(-1)).toBe("confirm");
    expect(await doc()).toBe(before);
    expect(await walls(page)).toBe(2);
  }
  // Onglet rechargé : question du navigateur, le projet reste.
  await page.evaluate(() => void location.reload());
  await expect.poll(() => asked.at(-1)).toBe("beforeunload");
  expect(await walls(page)).toBe(2);
});

/** Faux disque de la page : `window.disk[nom]` reçoit les octets écrits ; `refuse` fait échouer. */
const fakeDisk = (page) =>
  page.evaluate(() => {
    window.disk = {};
    window.refuse = false;
    window.diskFile = (key) => ({
      createWritable: async () => {
        if (window.refuse) throw new DOMException("écriture refusée", "NotAllowedError");
        return { write: async (x) => (window.disk[key] = [...x]), close: async () => {} };
      },
    });
    window.showSaveFilePicker = async () => window.diskFile("a");
  });
const modified = (page) => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.modified);
const diskSize = (page, key = "a") => page.evaluate((k) => window.disk[k]?.length ?? 0, key);

test("S14.2 : « Enregistrer sous » annulé ne change rien, « Enregistrer » écrit toujours dans le fichier", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await fakeDisk(page);
  await addWall(page);
  await page.locator("[data-file=save_as]").click();
  await expect.poll(() => modified(page)).toBe(false);
  const first = await diskSize(page);
  expect(first).toBeGreaterThan(0);

  await addWall(page, 3000);
  await page.evaluate(() => {
    window.showSaveFilePicker = async () => {
      throw new DOMException("annulé", "AbortError");
    };
  });
  const out = await page.evaluate(() => window.plancraft.backend.call("ui_action", { name: "save_as" }));
  expect(out).toBe(null);
  expect(await modified(page)).toBe(true);
  await page.evaluate(() => (window.disk = {}));
  await saveNow(page);
  expect(await diskSize(page)).toBeGreaterThan(0);
  expect(await modified(page)).toBe(false);
});

test("S14.2 : sans stockage privé, « Enregistrer » demande un fichier, sinon télécharge", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await fakeDisk(page);
  await page.evaluate(() => {
    navigator.storage.getDirectory = async () => {
      throw new DOMException("indisponible", "SecurityError");
    };
  });
  await addWall(page);
  // Choix annulé : rien d'écrit, rien de marqué.
  await page.evaluate(() => {
    window.pick = window.showSaveFilePicker;
    window.showSaveFilePicker = async () => {
      throw new DOMException("annulé", "AbortError");
    };
  });
  await saveNow(page);
  expect(await modified(page)).toBe(true);
  await page.evaluate(() => (window.showSaveFilePicker = window.pick));
  await page.locator("[data-file=save]").click();
  await expect.poll(() => modified(page)).toBe(false);
  expect(await diskSize(page)).toBeGreaterThan(0);
  // Sans sélecteur : téléchargement, à chaque projet neuf.
  await page.locator("[data-file=new]").click();
  await addWall(page);
  await page.evaluate(() => (window.showSaveFilePicker = undefined));
  await Promise.all([page.waitForEvent("download"), page.locator("[data-file=save]").click()]);
  await expect.poll(() => modified(page)).toBe(false);
});

test("S14.2 : écriture refusée sur le disque, le projet reste à enregistrer et la page le dit", async ({ page }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await fakeDisk(page);
  await addWall(page);
  await page.locator("[data-file=save_as]").click();
  await expect.poll(() => modified(page)).toBe(false);
  await addWall(page, 3000);
  await page.evaluate(() => (window.refuse = true));
  await page.locator("[data-file=save]").click();
  await expect(page.locator(".error[role=alert]")).toContainText("n'est pas enregistré");
  expect(await modified(page)).toBe(true);
  // Autorisation rendue : le même fichier reprend.
  await page.evaluate(() => {
    window.refuse = false;
    window.disk = {};
  });
  await page.locator("[data-file=save]").click();
  await expect.poll(() => modified(page)).toBe(false);
  expect(await diskSize(page)).toBeGreaterThan(0);
  await expect(page.locator(".error[role=alert]")).toHaveCount(0);
});

test("S14.2 : une version plus ancienne n'écrase pas la copie gardée plus récente", async ({ page, browserName }) => {
  test.skip(browserName === "webkit", "WebKit n'écrit pas dans son stockage privé sous Playwright");
  await start(page);
  await page.locator("[data-file=new]").click();
  await addWall(page);
  const old = await saved(page);
  // Date d'enregistrement à la seconde ou au millième : l'attente la rend différente.
  await page.waitForTimeout(1100);
  await addWall(page, 3000);
  await page.evaluate(() => window.plancraft.backend.raw("web_close"));
  await drop(page, "Nouveau projet.plancraft", old);
  await expect.poll(() => walls(page)).toBe(1);
  await addWall(page, 3000);
  await saveNow(page);
  const list = () => page.evaluate(() => window.plancraft.storage.list());
  expect(await list()).toEqual(["Nouveau projet.plancraft"]);
  await drop(page, "Nouveau projet.plancraft", old);
  await expect.poll(() => walls(page)).toBe(1);
  await saveNow(page);
  expect((await list()).sort()).toEqual(["Nouveau projet (2).plancraft", "Nouveau projet.plancraft"]);
});

test("S14.2 : fichier abîmé nommé tel quel, projet rangé sous une autre extension renommé", async ({ page, browserName }) => {
  await start(page);
  await page.locator("[data-file=new]").click();
  await addWall(page);
  const bytes = await saved(page);
  await drop(page, "p.plancraft", bytes.slice(0, bytes.length / 2));
  await expect(page.locator("[data-drop-error]")).toContainText("p.plancraft");
  await expect(page.locator("[data-drop-error]")).not.toContainText("/p.plancraft");
  await drop(page, "projet.zip", bytes);
  await expect.poll(() => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.path)).toBe("/projet.plancraft");
  if (browserName === "webkit") return;
  await saveNow(page);
  expect(await page.evaluate(() => window.plancraft.storage.list())).toEqual(["projet.plancraft"]);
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
  await cached(page);
  await page.reload();
  await page.waitForSelector("html[data-ready=true]", { timeout: 30_000 });
  const recent = page.locator("[data-recent]");
  await expect(recent).toHaveCount(2);
  await expect(recent.first()).toHaveAttribute("data-exists", "true");
  await recent.nth(1).locator("button.open").click();
  await expect(page.locator("[data-project]")).toHaveText("Essai");
});

/** Dépose des fichiers sur la page comme le ferait l'utilisateur (événements de glisser-déposer). */
async function dropFiles(page, files) {
  const payload = files.map(([name, bytes]) => [name, [...bytes]]);
  await page.evaluate(async (list) => {
    const dt = new DataTransfer();
    for (const [name, bytes] of list) dt.items.add(new File([new Uint8Array(bytes)], name));
    const target = document.querySelector(".web");
    target.dispatchEvent(new DragEvent("dragenter", { dataTransfer: dt, bubbles: true, cancelable: true }));
    target.dispatchEvent(new DragEvent("dragover", { dataTransfer: dt, bubbles: true, cancelable: true }));
    target.dispatchEvent(new DragEvent("drop", { dataTransfer: dt, bubbles: true, cancelable: true }));
  }, payload);
}

const corpus = (rel) => readFileSync(new URL(`../../../tests/corpus/${rel}`, import.meta.url));

test("S25.9 REQ-07, REQ-08, REQ-10 : dépôt d'un projet, puis d'un plan et d'un fichier inconnu", async ({ page }) => {
  await start(page);
  // REQ-10 : un `.plancraft` déposé s'ouvre.
  await dropFiles(page, [["appartement.plancraft", corpus("reference/appartement.plancraft")]]);
  await expect
    .poll(() => page.evaluate(() => window.plancraft.backend.raw("ui_state").status.project))
    .toBeTruthy();
  await expect(page.locator("[data-home]")).toHaveCount(0);
  const doc = await page.evaluate(() => window.plancraft.doc());
  // REQ-07, REQ-08 : deux fichiers déposés, deux appels ; l'image va dans le projet ouvert, le
  // fichier inconnu donne une erreur qui le nomme.
  await dropFiles(page, [
    ["plan.png", corpus("pdf_underlay/imagemagick-plan.png")],
    ["bruit.bin", Buffer.from([0, 200, 13, 7, 255, 1, 0, 9])],
  ]);
  await expect(page.locator("[data-drop-error]")).toHaveCount(1);
  await expect(page.locator("[data-drop-error]")).toContainText("bruit.bin");
  expect(await page.evaluate(() => window.plancraft.doc())).toBe(doc);
  // L'import est dans l'historique du projet : il s'annule comme `underlay.import`.
  const ops = await page.evaluate(() => {
    const p = window.plancraft;
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "history.list", input: { doc: p.doc() } }))).ops;
  });
  expect(ops.map((o) => o.command)).toContain("underlay.import");
});

/** Nombre d'éléments choisis dans le document affiché. */
const selected = (page) =>
  page.evaluate(() => {
    const p = window.plancraft;
    return JSON.parse(p.app.call("web_execute", JSON.stringify({ name: "selection.get", input: { doc: p.doc() } }))).object_ids.length;
  });

test("S24.17 REQ-01, REQ-10, REQ-11, REQ-14 : rectangle, menu contextuel, copie et suppression", async ({ page }) => {
  await start(page);
  await newProject(page);
  const doc = await page.evaluate(() => window.plancraft.doc());
  const { levels } = await call(page, "ui_state");
  for (const y of [0, 1500]) {
    await call(page, "web_execute", {
      name: "wall.create",
      input: { doc, level_id: levels.active, points: [[0, y], [3000, y]], thickness: 200 },
    });
  }
  await call(page, "ui_action", { name: "fit" });
  const box = await page.locator("canvas").first().boundingBox();
  // Rectangle de gauche à droite autour des deux murs, depuis les coins de la vue.
  await page.mouse.move(box.x + 6, box.y + 6);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 4 });
  await page.mouse.move(box.x + box.width - 6, box.y + box.height - 6, { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => selected(page)).toBe(2);
  // Clic droit : le menu propose les cinq entrées ; Dupliquer ajoute deux murs.
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { button: "right" });
  const menu = page.locator("[data-context-menu]");
  await expect(menu.locator("[data-entry]")).toHaveCount(7);
  await menu.locator("[data-entry=duplicate]").click();
  await expect(menu).toHaveCount(0);
  await expect.poll(() => walls(page)).toBe(4);
  // Suppr retire la sélection (les copies) en une opération, Ctrl+Z la rend.
  await page.keyboard.press("Delete");
  await expect.poll(() => walls(page)).toBe(2);
  await page.keyboard.press("Control+z");
  await expect.poll(() => walls(page)).toBe(4);
});

test("S25.4 REQ-02, REQ-04 : F1 ouvre le panneau Aide, page lue sans réseau", async ({ page, context, browserName }) => {
  test.skip(browserName === "webkit", "service worker non pris en charge par WebKit sous Playwright");
  await start(page);
  // Hors ligne après un premier chargement : les fichiers viennent du service worker.
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.reload();
  await page.waitForSelector("html[data-ready=true]");
  await newProject(page);
  await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller))).toBe(true);
  await context.setOffline(true);
  const failed = [];
  page.on("requestfailed", (r) => failed.push(r.url()));
  await page.locator("canvas[tabindex]").focus();
  await page.keyboard.press("F1");
  const help = await page.evaluate(() => JSON.parse(window.plancraft.app.call("ui_state", "{}")).help);
  expect(help.help_id).toMatch(/^guide\./);
  expect(help.seq).toBeGreaterThan(0);
  const panel = page.locator("[data-help-panel]");
  await expect(panel).toBeVisible();
  await expect(panel).toContainText("guide");
  await expect(panel.locator("a.help-online, .help-online a")).toHaveAttribute("href", /^https:\/\/plancraft\.ptitetete\.org\/guide\//);
  // Aide d'un outil : page des murs, embarquée dans l'application.
  const topic = await call(page, "web_execute", { name: "help.topic", input: { id: "tool:wall" } });
  expect(topic.help_id).toBe("guide.walls");
  expect(topic.html.length).toBeGreaterThan(100);
  expect(failed).toEqual([]);
  await context.setOffline(false);
});

test("S14.13 : proposition en attente, aperçu, retouche, validation et rejet", async ({ page }) => {
  await start(page);
  await newProject(page);
  const propose = () =>
    page.evaluate(() => {
      const p = window.plancraft;
      const exec = (name, input) =>
        JSON.parse(p.app.call("web_execute", JSON.stringify({ name, input: { doc: p.doc(), ...input } })));
      const level = exec("level.list", {}).levels[0].level_id;
      const step = { command: "partition.create", input: { level_id: level, points: [[0, 0], [2570, 0]] } };
      const id = exec("proposal.create", { title: "Cloison", steps: [step] }).proposal_id;
      p.backend.changed();
      return id;
    });
  /** Pixels magenta du canevas des tracés, relus après le prochain dessin. */
  const magenta = () =>
    page.evaluate(() => {
      const c = document.querySelector("canvas.overlay");
      const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
      let n = 0;
      for (let i = 0; i < d.length; i += 4) if (d[i] > 180 && d[i + 1] < 80 && d[i + 2] > 60 && d[i + 3] > 200) n += 1;
      return n;
    });

  await propose();
  const band = page.locator("[data-proposal]");
  await expect(band.locator("[data-param=length]")).toContainText("2,57 m");
  await expect.poll(magenta).toBeGreaterThan(50);
  expect(await walls(page)).toBe(0);

  await band.locator("[data-edit-proposal]").click();
  await band.locator("[data-param=length] input").fill("3,00");
  await band.locator("[data-param=length] input").press("Enter");
  await expect(band.locator("[data-param=length] input")).toHaveValue("3,00 m");
  expect(await walls(page)).toBe(0);

  await band.locator("[data-apply-proposal]").click();
  await expect(band).toHaveCount(0);
  expect(await walls(page)).toBe(1);

  await propose();
  await expect.poll(magenta).toBeGreaterThan(50);
  await page.locator("[data-proposal]").focus();
  await page.keyboard.press("Escape");
  await expect(band).toHaveCount(0);
  await expect.poll(magenta).toBe(0);
  expect(await walls(page)).toBe(1);
});
