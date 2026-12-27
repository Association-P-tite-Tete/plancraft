import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";
import plancraftTokens from "../shared/tokens/vite-plugin.js";

// Application navigateur (S14.2) : panneaux de l'application de bureau (apps/desktop/ui), vue
// plan dans un canevas, cœur en WebAssembly (pkg/, construit par build-wasm.sh).
const stub = fileURLToPath(new URL("./src/no-tauri.js", import.meta.url));

/** Service worker (REQ-08) : liste des fichiers de l'application, à garder pour relancer sans
 * réseau ; la version change à chaque construction. */
function serviceWorker() {
  return {
    name: "plancraft-service-worker",
    apply: "build",
    generateBundle(_, bundle) {
      const files = ["./", "./index.html", "./manifest.webmanifest", ...Object.keys(bundle).map((f) => `./${f}`)];
      const version = `${Date.now()}`;
      const source = `// Généré à la construction (vite.config.js).
const CACHE = "plancraft-${version}";
const FILES = ${JSON.stringify(files)};
self.addEventListener("install", (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(FILES)).then(() => self.skipWaiting()));
});
self.addEventListener("activate", (e) => {
  e.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});
self.addEventListener("fetch", (e) => {
  if (e.request.method !== "GET") return;
  e.respondWith(
    caches.match(e.request, { ignoreSearch: true, ignoreVary: true }).then((hit) => hit ?? fetch(e.request)),
  );
});
`;
      this.emitFile({ type: "asset", fileName: "sw.js", source });
    },
  };
}

export default defineConfig({
  plugins: [svelte(), plancraftTokens(), serviceWorker()],
  base: "./",
  worker: { format: "es" },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 4096 },
  server: { fs: { allow: [".", "../desktop/ui", "../shared", "../../assets", "../../design"] } },
  resolve: {
    dedupe: ["svelte"],
    alias: { "@tauri-apps/api/core": stub, "@tauri-apps/api/event": stub },
    ...(process.env.VITEST ? { conditions: ["browser"] } : {}),
  },
  test: { environment: "jsdom", include: ["src/**/*.test.js"] },
});
