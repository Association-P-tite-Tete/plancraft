// Hôte MCP Apps minimal : sert la ressource dans une iframe et relaie tools/call au serveur stdio.
const { spawn } = require('child_process');
const { chromium } = require('playwright');
const readline = require('readline');
const bin = process.argv[2];
const srv = spawn(bin, ['mcp'], { stdio: ['pipe', 'pipe', 'inherit'], env: { ...process.env, PLANCRAFT_DATA_DIR: '/tmp/claude-0/sp/data' } });
const meta = { 'io.modelcontextprotocol/protocolVersion': '2026-07-28', 'io.modelcontextprotocol/clientCapabilities': { extensions: { 'io.modelcontextprotocol/ui': { mimeTypes: ['text/html;profile=mcp-app'] } } }, 'io.modelcontextprotocol/clientInfo': { name: 'hote', version: '0' } };
let id = 0; const waits = {};
readline.createInterface({ input: srv.stdout }).on('line', l => { const m = JSON.parse(l); if (waits[m.id]) { waits[m.id](m); delete waits[m.id]; } });
function call(method, params) { const i = ++id; return new Promise(r => { waits[i] = r; srv.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: i, method, params: { ...params, _meta: meta } }) + '\n'); }); }
(async () => {
  const doc = (await call('tools/call', { name: 'project.new', arguments: { name: 'Maison' } })).result.structuredContent.doc;
  const level = (await call('tools/call', { name: 'level.list', arguments: { doc } })).result.structuredContent.levels[0].level_id;
  await call('tools/call', { name: 'wall.create', arguments: { doc, level_id: level, points: [[0,0],[4000,0],[4000,3000],[0,3000]], closed: true } });
  const app = await call('tools/call', { name: 'view.app', arguments: { doc } });
  const html = (await call('resources/read', { uri: app.result.structuredContent.resource_uri })).result.contents[0].text;
  const browser = await chromium.launch(); const page = await browser.newPage({ viewport: { width: 700, height: 650 } });
  const log = [];
  page.on('console', m => console.log('console:', m.text()));
  await page.exposeFunction('hostCall', async (method, params) => { log.push(method + (params && params.name ? ' ' + params.name : '')); if (method === 'tools/call') return (await call('tools/call', params)).result; return {}; });
  await page.setContent(`<iframe id=f style="width:660px;height:600px;border:1px solid #ccc"></iframe><script>
    const f = document.getElementById('f');
    window.addEventListener('message', async e => { const m = e.data; if (e.source !== f.contentWindow || !m || !m.method) return;
      if (m.method === 'ui/notifications/initialized') { f.contentWindow.postMessage({jsonrpc:'2.0', method:'ui/notifications/tool-input', params:{arguments:${JSON.stringify({ doc })}}}, '*'); return; }
      if (m.id === undefined) return;
      if (m.method === 'ui/update-model-context') window.ctx = m.params;
      const result = m.method === 'ui/initialize' ? {protocolVersion:'2026-01-26', hostCapabilities:{}, hostInfo:{name:'h',version:'0'}, hostContext:{}} : await window.hostCall(m.method, m.params);
      f.contentWindow.postMessage({jsonrpc:'2.0', id:m.id, result}, '*'); });
    f.srcdoc = ${JSON.stringify(html).split("</").join("<\\/")};
  </script>`);
  const fr = page.frameLocator('#f');
  await fr.locator('#view[src^="data:"]').waitFor();
  await page.screenshot({ path: 'plan.png' });
  // Clic sur le mur du bas : milieu horizontal, repère par l'image (bbox inconnue ici : on vise la ligne du mur par balayage).
  const box = await fr.locator('#view').boundingBox();
  let ctx = null;
  for (let y = box.height * 0.5; y < box.height && !ctx; y += 3) {
    await fr.locator('#view').click({ position: { x: box.width / 2, y } });
    await page.waitForTimeout(150);
    const c = await page.evaluate(() => window.ctx);
    if (c && c.structuredContent.plancraft_selection.category === 'wall') ctx = c;
  }
  console.log('contexte agent :', JSON.stringify(ctx));
  console.log('statut :', await fr.locator('#status').textContent());
  await page.screenshot({ path: 'select.png' });
  await fr.locator('#mode-3d').click(); await page.waitForTimeout(1500);
  const v = fr.locator('#view'); const b = await v.boundingBox();
  await page.mouse.move(b.x + 300, b.y + 200); await page.mouse.down(); await page.mouse.move(b.x + 380, b.y + 220, { steps: 5 }); await page.mouse.up();
  await page.waitForTimeout(1500);
  await page.screenshot({ path: '3d.png' });
  console.log('appels :', [...new Set(log)].join(', '));
  await browser.close(); srv.stdin.end();
})();
