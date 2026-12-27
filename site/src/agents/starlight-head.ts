// Ajoute aux pages du guide le JSON-LD et le lien vers la version Markdown.
import { defineRouteMiddleware } from "@astrojs/starlight/route-data";
import { graphe, jsonLd } from "./identite.mjs";

export const onRequest = defineRouteMiddleware((context) => {
  const { entry, head } = context.locals.starlightRoute;
  const lang = entry.id.startsWith("en/") ? "en" : "fr";
  const racine = lang === "fr" ? "/guide/" : "/en/guide/";
  const path = `/${entry.id}/`;
  const { title, description } = entry.data;
  const data = graphe({
    path,
    title,
    description,
    lang,
    type: "TechArticle",
    parent: path === racine ? undefined : { path: racine, title: "Guide" },
  });
  head.push(
    { tag: "link", attrs: { rel: "alternate", type: "text/markdown", href: `${path}index.md` }, content: "" },
    { tag: "script", attrs: { type: "application/ld+json" }, content: jsonLd(data) },
  );
});
