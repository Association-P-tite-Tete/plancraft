// Banc navigateur S00.8 : sert web/ et le module wasm, ouvre la page dans Chromium (Playwright)
// et imprime les mesures. Usage : node web/banc.mjs <chemin du .wasm> [capture.png]
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const ici = dirname(fileURLToPath(import.meta.url));
const wasm = readFileSync(process.argv[2]);
const serveur = createServer((req, res) => {
  if (req.url.endsWith(".wasm")) {
    res.writeHead(200, { "content-type": "application/wasm" }); res.end(wasm);
  } else {
    res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
    res.end(readFileSync(join(ici, "index.html")));
  }
}).listen(0);
const port = serveur.address().port;
const navigateur = await chromium.launch();
const page = await navigateur.newPage();
await page.goto(`http://127.0.0.1:${port}/`);
await page.waitForFunction(() => window.resultats && window.resultats.length === 2, null, { timeout: 120000 });
const resultats = await page.evaluate(() => window.resultats);
console.log(navigateur.version(), JSON.stringify(resultats));
if (process.argv[3]) await page.screenshot({ path: process.argv[3], fullPage: true });
await navigateur.close();
serveur.close();
process.exit(resultats.every((r) => r.ferme) ? 0 : 1);
