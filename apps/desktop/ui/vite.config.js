import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Panneaux de l'application de bureau (S14.1) : une seule page, trois webviews enfants
// (`#toolbar`, `#side`, `#status`) placées autour de la vue plan native.
export default defineConfig({
  plugins: [svelte()],
  base: "./",
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
  server: { fs: { allow: ["..", "../../../assets"] } },
  resolve: process.env.VITEST ? { conditions: ["browser"] } : undefined,
  test: { environment: "jsdom", include: ["src/**/*.test.js"], setupFiles: ["src/test-setup.js"] },
});
