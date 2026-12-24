// Guide utilisateur (S25.5) : réécrit les pages de docs/user à la construction.
// - `{{t:clé}}` devient le libellé de l'interface dans la langue de la page, lu dans les
//   catalogues de l'application : un libellé n'est jamais recopié à la main.
// - Un lien `page.md#ancre` devient l'adresse de la page du guide dans la même langue.
// Une clé ou une page absente fait échouer la construction (REQ-06).
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { join, dirname, basename } from "node:path";
import { fileURLToPath } from "node:url";
import { visit } from "unist-util-visit";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const GUIDE = join(ROOT, "docs/user");
const LOCALES = join(ROOT, "crates/plancraft-i18n/locales");
const TAG = /\{\{t:([a-z0-9_-]+)\}\}/g;

const catalogs = {};
function catalog(lang) {
  if (catalogs[lang]) return catalogs[lang];
  const out = {};
  for (const f of readdirSync(join(LOCALES, lang)).filter((f) => f.endsWith(".ftl"))) {
    for (const line of readFileSync(join(LOCALES, lang, f), "utf8").split("\n")) {
      const m = /^([a-z][a-z0-9_-]*)\s*=\s*(.*)$/.exec(line);
      if (m) out[m[1]] = m[2].trim();
    }
  }
  return (catalogs[lang] = out);
}

/** Langue d'un fichier du guide (`docs/user/<langue>/page.md`), sinon `null`. */
function langOf(file) {
  const path = file?.path ?? file?.history?.[0] ?? "";
  const m = /docs[\\/]user[\\/](fr|en)[\\/]/.exec(path);
  return m ? m[1] : null;
}

export function remarkGuide() {
  return (tree, file) => {
    const lang = langOf(file);
    if (!lang) return;
    const strings = catalog(lang);
    const where = `docs/user/${lang}/${basename(file.path ?? "")}`;
    // Starlight lit `:clé` comme une directive : `{{t` + directive `clé` + `}}` redevient du texte.
    visit(tree, (node) => Array.isArray(node.children), (parent) => {
      const c = parent.children;
      for (let i = 0; i + 2 < c.length; i++) {
        const [a, d, b] = [c[i], c[i + 1], c[i + 2]];
        if (a.type === "text" && a.value.endsWith("{{t") && d.type === "textDirective" && b.type === "text" && b.value.startsWith("}}")) {
          c.splice(i, 3, { type: "text", value: `${a.value}:${d.name}${b.value}` });
          // Le texte recollé peut ouvrir la balise suivante : il est repris au tour suivant.
          i--;
        }
      }
    });
    visit(tree, "text", (node) => {
      node.value = node.value.replace(TAG, (_, key) => {
        if (!(key in strings)) throw new Error(`${where} : clé d'interface inconnue {{t:${key}}}`);
        return strings[key];
      });
      if (node.value.includes("{{t")) throw new Error(`${where} : balise de libellé non remplacée « ${node.value} »`);
    });
    visit(tree, "link", (node) => {
      const m = /^([a-z0-9_-]+)\.md(#.*)?$/.exec(node.url);
      if (!m) return;
      if (!existsSync(join(GUIDE, lang, `${m[1]}.md`))) {
        throw new Error(`${where} : lien vers une page absente « ${node.url} »`);
      }
      const page = m[1] === "index" ? "" : `${m[1]}/`;
      node.url = `${lang === "fr" ? "" : "/en"}/guide/${page}${m[2] ?? ""}`;
    });
  };
}
