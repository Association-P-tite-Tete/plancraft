// Essais de l'application navigateur (S14.2) sur la page construite (`npm run build`), servie
// par `vite preview`. Navigateurs : PLANCRAFT_BROWSERS (liste séparée par des virgules,
// chromium par défaut ; la CI essaie chromium, firefox et webkit, REQ-07).
import { defineConfig, devices } from "@playwright/test";

const wanted = (process.env.PLANCRAFT_BROWSERS || "chromium").split(",").map((s) => s.trim());
const all = {
  chromium: devices["Desktop Chrome"],
  // Firefox sans écran ni GPU (CI) n'a pas de WebGL : la CI le lance avec fenêtre sur un écran
  // virtuel (PLANCRAFT_FIREFOX_HEADED, xvfb-run), WebGL forcé sur le rendu logiciel de Mesa.
  firefox: {
    ...devices["Desktop Firefox"],
    headless: !process.env.PLANCRAFT_FIREFOX_HEADED,
    launchOptions: { firefoxUserPrefs: { "webgl.force-enabled": true, "webgl.disabled": false } },
  },
  webkit: devices["Desktop Safari"],
};

export default defineConfig({
  testDir: "tests",
  timeout: 60_000,
  workers: 1,
  reporter: [["list"]],
  use: { baseURL: "http://localhost:4173/", locale: "fr-FR", trace: "off" },
  projects: [
    ...wanted
      .filter((n) => all[n])
      .map((name) => ({ name, use: { ...all[name] }, testIgnore: /captures\.spec\.js/ })),
    // Captures du guide utilisateur (S25.5/REQ-03) : `npx playwright test --project=captures`,
    // taille et thème fixes pour des images stables.
    {
      name: "captures",
      testMatch: /captures\.spec\.js/,
      use: { ...devices["Desktop Chrome"], viewport: { width: 1280, height: 800 }, colorScheme: "light" },
    },
  ],
  webServer: {
    command: "npx vite preview --port 4173 --strictPort",
    url: "http://localhost:4173/",
    reuseExistingServer: !process.env.CI,
  },
});
