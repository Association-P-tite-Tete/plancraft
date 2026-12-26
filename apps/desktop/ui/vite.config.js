import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import plancraftTokens from "../../shared/tokens/vite-plugin.js";

// Panneaux de l'application de bureau (S14.1) : une seule page, trois webviews enfants
// (`#toolbar`, `#side`, `#status`) placées autour de la vue plan native.
export default defineConfig({
  plugins: [svelte(), plancraftTokens()],
  base: "./",
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
  server: { fs: { allow: ["..", "../../shared", "../../../assets", "../../../design"] } },
  resolve: process.env.VITEST ? { conditions: ["browser"] } : undefined,
  test: { environment: "jsdom", include: ["src/**/*.test.js"], setupFiles: ["src/test-setup.js"], css: { include: [/Preferences/, /VariantCompare/] } },
});
