// @ts-check
import { defineConfig } from "astro/config";

// Site de présentation de PlanCraft, publié sur GitHub Pages.
export default defineConfig({
  site: "https://plancraft.ptitetete.org",
  trailingSlash: "ignore",
  i18n: {
    locales: ["fr", "en"],
    defaultLocale: "fr",
    routing: { prefixDefaultLocale: false },
  },
});
