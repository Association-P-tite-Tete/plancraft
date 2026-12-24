import { test } from "@playwright/test";
test.use({ viewport: { width: 1280, height: 800 }, actionTimeout: 3000, locale: "fr-FR" });
test("u", async ({ page: p }) => {
  test.setTimeout(170000);
  await p.goto("./"); await p.waitForSelector("html[data-ready=true]", { timeout: 40000 });
  await p.locator("main button, .home button", { hasText: /^Nouveau projet/ }).last().click();
  await p.locator("input[type=text], input:not([type])").last().fill("Essai");
  for (let i = 0; i < 3; i++) await p.getByRole("button", { name: "Suivant" }).click();
  await p.getByRole("button", { name: "Créer" }).click(); await p.waitForTimeout(800);
  const b = await p.locator("canvas").first().boundingBox();
  const click = async (x, y, o) => { await p.mouse.move(b.x + x, b.y + y, { steps: 3 }); await p.waitForTimeout(80); await p.mouse.click(b.x + x, b.y + y, o); await p.waitForTimeout(150); };
  await p.locator("[data-tool=wall]").click();
  await click(80, 60); await click(620, 60); await click(620, 400); await click(80, 400); await click(80, 60);
  const ops = () => p.evaluate(() => { const a = window.plancraft; const r = JSON.parse(a.app.call("web_execute", JSON.stringify({ name: "history.list", input: { doc: a.doc() } }))); return r; });
  const last = async (l) => { const r = await ops(); const o = r.entries || r.ops || r.operations; const m = await p.evaluate(() => [...document.querySelectorAll("[role=alert],[role=status]")].map((e) => e.textContent.trim()).filter(Boolean).join(" // ").slice(0, 200)); console.log(l, "->", o.length, JSON.stringify(o.at(-1).command || o.at(-1).label), "|", m); await p.screenshot({ path: `/tmp/x/v-${l}.png` }); };
  const tool = async (t, id) => { await p.locator(`[data-trade=${t}]`).click(); await p.locator(`[data-tool=${id}]`).click(); await p.waitForTimeout(200); };
  const step = async (l, f) => { try { await f(); await last(l); } catch (e) { console.log(l, "ERR", e.message.split("\n")[0]); } };
  const sel = async () => { await p.locator("[data-tool=select]").first().click(); };
  await step("cab", async () => { await tool("kitchen_bath", "cabinet"); await click(150, 385); await click(190, 385); });

  const seln = () => p.evaluate(() => { const a = window.plancraft; return JSON.stringify(JSON.parse(a.app.call("web_execute", JSON.stringify({ name: "selection.get", input: { doc: a.doc() } }))).selection?.map((x) => x.category)); });
  await step("w1", async () => { await sel(); await click(150, 380); console.log(await seln()); await p.keyboard.down("Shift"); await click(190, 380); await p.keyboard.up("Shift"); console.log(await seln()); await tool("kitchen_bath", "worktop"); console.log(await seln()); await p.keyboard.press("Enter"); await p.waitForTimeout(200); });
  await step("w2", async () => { await tool("kitchen_bath", "worktop"); await click(150, 380); console.log(await seln()); await p.keyboard.press("Enter"); await p.waitForTimeout(200); });
  await step("c1", async () => { await tool("kitchen_bath", "cutout"); await click(165, 380); });
  await step("c2", async () => { await sel(); await click(150, 365); console.log(await seln()); await tool("kitchen_bath", "cutout"); await click(165, 380); });
  await step("b1", async () => { await sel(); await click(150, 365); await tool("kitchen_bath", "backsplash"); await p.keyboard.press("Enter"); await p.waitForTimeout(200); });

  await step("tableau", async () => { await tool("electricity", "panel"); await click(80, 250); await p.locator("button[aria-label*=panneau i]").last().click(); await p.getByRole("menuitem", { name: "Tableau" }).click(); await tool("electricity", "outlet"); await click(300, 75); await click(400, 75); });
  await step("tableau2", async () => { for (const n of ["Bibliothèque", "Journal", "Inspecteur"]) { const t = p.getByRole("tab", { name: n }); await t.locator("xpath=..").getByRole("button").last().click().catch(() => {}); } await p.waitForTimeout(300); console.log(await p.evaluate(() => (document.querySelector("aside:last-of-type, .right, .dock") || document.body).innerText.slice(0, 900))); });
});
