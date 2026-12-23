// Fichiers pour les agents IA, tirés des pages construites pour ne jamais se périmer :
// - `index.md` à côté de chaque `index.html` (servi selon `Accept`, voir public/.htaccess) ;
// - `llms.txt` (https://llmstxt.org), sommaire du site ;
// - `sitemap.xml`, à l'adresse déclarée dans robots.txt.
// La construction échoue si une page n'a ni titre, ni contenu, ni JSON-LD, ou si un lien Markdown
// interne ne mène à aucune page.
import { copyFileSync, existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { fromHtml } from "hast-util-from-html";
import { matches, select, selectAll } from "hast-util-select";
import { toMdast } from "hast-util-to-mdast";
import { gfmToMarkdown } from "mdast-util-gfm";
import { toMarkdown } from "mdast-util-to-markdown";
import { visit, SKIP } from "unist-util-visit";
import { REPO, SITE } from "./identite.mjs";

// Décor, navigation et boutons de page : rien à lire pour un agent.
const HORS_TEXTE = "script, style, svg, nav, [aria-hidden=true], .pagination-links, .dot, .sl-anchor-link";

const attr = (tree, selector, name) => select(selector, tree)?.properties?.[name];
const texte = (node) => {
  let out = "";
  visit(node, "text", (t) => { out += t.value; });
  return out.replace(/\s+/g, " ").trim();
};

/** Lit une page construite ; `null` si elle n'est pas à publier (404). */
export function lirePage(html, chemin) {
  const tree = fromHtml(html);
  const main = select("main", tree);
  const h1 = main && select("h1", main);
  if (!h1) throw new Error(`${chemin} : pas de <h1> dans <main>`);
  const ld = select('script[type="application/ld+json"]', tree);
  if (!ld) throw new Error(`${chemin} : pas de JSON-LD`);
  JSON.parse(ld.children[0].value);

  const url = `${SITE}${chemin}`;
  visit(main, "element", (node, index, parent) => {
    if (parent && index !== undefined && matches(HORS_TEXTE, node)) {
      parent.children.splice(index, 1);
      return [SKIP, index];
    }
    // Éléments en ligne séparés par la seule feuille de style : sans espace, leurs mots se collent.
    const avant = parent?.children[index - 1];
    if (avant?.type === "element" || (avant?.type === "text" && !/\s$/.test(avant.value))) {
      if (matches(".state, .v, .tag", node) || (node.tagName === "a" && avant.tagName === "a")) {
        parent.children.splice(index, 0, { type: "text", value: " " });
        return [SKIP, index + 1];
      }
    }
    // Adresses absolues : un fichier Markdown se lit hors du site.
    for (const p of ["href", "src"]) {
      if (node.properties?.[p]) node.properties[p] = new URL(node.properties[p], url).href;
    }
  });
  const corps = toMarkdown(toMdast(main), { extensions: [gfmToMarkdown()], bullet: "-" }).trim();
  return {
    chemin,
    url,
    lang: attr(tree, "html", "lang"),
    titre: (attr(tree, 'meta[property="og:title"]', "content") ?? texte(h1)).replace(/ · PlanCraft$/, ""),
    description: attr(tree, 'meta[name="description"]', "content") ?? "",
    liens: selectAll("a[href]", main).map((a) => a.properties.href),
    corps,
  };
}

export function versMarkdown(p) {
  const tete = [`title: ${JSON.stringify(p.titre)}`];
  if (p.description) tete.push(`description: ${JSON.stringify(p.description)}`);
  tete.push(`url: ${p.url}`, `lang: ${p.lang}`);
  return `---\n${tete.join("\n")}\n---\n\n${p.corps}\n`;
}

export function llmsTxt(pages) {
  const ligne = (p) => `- [${p.titre}](${p.url}index.md)${p.description ? ` : ${p.description}` : ""}`;
  const section = (titre, choix) => `## ${titre}\n\n${pages.filter(choix).map(ligne).join("\n")}\n`;
  const guide = (p) => /^\/(en\/)?guide\//.test(p.chemin);
  const accueil = pages.find((p) => p.chemin === "/");
  return [
    `# PlanCraft\n\n> ${accueil.description}\n`,
    `PlanCraft est en développement par l'association P'tite Tête (loi 1901, France) et n'est pas encore téléchargeable. Le code est libre (MIT ou Apache 2.0). Les images de l'interface sont des maquettes.\n`,
    `Chaque page du site existe en Markdown : ajouter \`index.md\` à son adresse, ou la demander avec \`Accept: text/markdown\`.\n`,
    `Le serveur MCP de PlanCraft fonctionne sur l'ordinateur de l'utilisateur, avec le logiciel. Il n'y a pas de serveur MCP hébergé à cette adresse.\n`,
    section("Site", (p) => p.lang === "fr" && !guide(p)),
    section("Guide utilisateur", (p) => p.lang === "fr" && guide(p)),
    section("English", (p) => p.lang === "en" && !guide(p)),
    section("User guide (English)", (p) => p.lang === "en" && guide(p)),
    `## Projet\n\n- [Code source](${REPO}) : dépôt GitHub, tickets et documentation technique\n- [Commandes](${REPO}/blob/main/docs/commands.md) : catalogue des commandes, communes à l'application, à la ligne de commande et à MCP\n`,
  ].join("\n");
}

export function agents() {
  return {
    name: "plancraft-agents",
    hooks: {
      "astro:build:done": ({ dir, logger }) => {
        const dist = fileURLToPath(dir);
        const chemins = readdirSync(dist, { recursive: true })
          .map((f) => `/${f.replaceAll("\\", "/")}`)
          .filter((f) => f.endsWith("/index.html"))
          .map((f) => f.slice(0, -"index.html".length))
          .sort();
        const pages = chemins.map((c) => lirePage(readFileSync(join(dist, c, "index.html"), "utf8"), c));

        for (const p of pages) {
          for (const lien of p.liens) {
            const u = new URL(lien);
            const cible = decodeURIComponent(u.pathname);
            if (u.origin === SITE && !existsSync(join(dist, cible, cible.endsWith("/") ? "index.html" : ""))) {
              throw new Error(`${p.chemin} : lien vers une page absente « ${lien} »`);
            }
          }
          writeFileSync(join(dist, p.chemin, "index.md"), versMarkdown(p));
        }
        writeFileSync(join(dist, "llms.txt"), llmsTxt(pages));

        // @astrojs/sitemap découpe par tranches de 45 000 adresses : une seule ici.
        copyFileSync(join(dist, "sitemap-0.xml"), join(dist, "sitemap.xml"));
        const plan = readFileSync(join(dist, "sitemap.xml"), "utf8");
        for (const p of pages) {
          if (!plan.includes(`<loc>${p.url}</loc>`)) throw new Error(`${p.chemin} : absente de sitemap.xml`);
        }
        logger.info(`${pages.length} pages en Markdown, llms.txt et sitemap.xml`);
      },
    },
  };
}
