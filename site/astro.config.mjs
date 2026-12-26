// @ts-check
import { readFileSync } from "node:fs";
import { defineConfig } from "astro/config";
import starlight from "@astrojs/starlight";
import { remarkGuide } from "./src/guide/remark-guide.mjs";
import { agents } from "./src/agents/integration.mjs";

// Pages du guide utilisateur (S25.5), dans l'ordre du sommaire.
const toc = readFileSync(new URL("../docs/user/sommaire.yaml", import.meta.url), "utf8")
  .split("\n")
  .map((l) => /^\s*-\s*([a-z0-9_-]+)\s*$/.exec(l)?.[1])
  .filter(Boolean);

// Site de présentation de PlanCraft, hébergé chez Hostinger. Le guide utilisateur est publié par
// Starlight sous /guide/ (français) et /en/guide/ (anglais).
export default defineConfig({
  site: "https://plancraft.ptitetete.org",
  trailingSlash: "ignore",
  i18n: {
    locales: ["fr", "en"],
    defaultLocale: "fr",
    routing: { prefixDefaultLocale: false },
  },
  markdown: { remarkPlugins: [remarkGuide] },
  integrations: [
    starlight({
      title: { fr: "Guide PlanCraft", en: "PlanCraft guide" },
      disable404Route: true,
      pagefind: false,
      routeMiddleware: "./src/agents/starlight-head.ts",
      sidebar: [
        { label: "Guide", translations: { en: "Guide" }, items: ["guide", ...toc.map((p) => `guide/${p}`)] },
      ],
    }),
    // Après Starlight, qui écrit le plan du site.
    agents(),
  ],
});
