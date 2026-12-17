// Jetons de design (S14.7) : variables de style générées depuis design/tokens.json, pour le bureau
// et le navigateur. Rien n'est copié à la main : la construction relit le fichier de jetons.
//
// Variables : `--ink`, `--trade-electricity`, `--phase-new`, `--surface-paper`, `--font-title`,
// `--radius-small`, `--space-m`… Thème clair par défaut ; `data-theme="dark"` sur la racine, ou
// `data-theme="system"` avec un système en sombre, donne le thème sombre.

const THEMES = ["light", "dark"];

/** Nom de variable d'un chemin de jeton : `trade.kitchen_bath` → `--trade-kitchen-bath`. */
export function varName(path) {
  return `--${path.replaceAll(".", "-").replaceAll("_", "-")}`;
}

/** Jetons de couleur à plat : `{ "trade.water": { light, dark } }`. */
export function colors(tokens) {
  const out = {};
  const walk = (node, path) => {
    if (node && typeof node === "object" && !Array.isArray(node)) {
      const keys = Object.keys(node);
      if (keys.length === 2 && THEMES.every((t) => keys.includes(t))) {
        out[path.join(".")] = node;
        return;
      }
      for (const [k, v] of Object.entries(node)) {
        if (["contrast", "font", "radius", "space", "version"].includes(k) || k.startsWith("$")) continue;
        walk(v, [...path, k]);
      }
    }
  };
  walk(tokens, []);
  return out;
}

function block(selector, vars) {
  return `${selector} {\n${vars.map(([k, v]) => `  ${k}: ${v};`).join("\n")}\n}\n`;
}

/** Feuille de style des jetons : variables des deux thèmes, polices, rayons, espacements. */
export function toCss(tokens) {
  const cs = Object.entries(colors(tokens));
  const theme = (t) => cs.map(([path, v]) => [varName(path), v[t].toLowerCase()]);
  const fixed = [];
  for (const [role, f] of Object.entries(tokens.font ?? {})) {
    const fallback = role === "mono" ? "ui-monospace, monospace" : "system-ui, sans-serif";
    fixed.push([varName(`font.${role}`), `"${f.family}", ${fallback}`]);
  }
  for (const group of ["radius", "space"]) {
    for (const [k, v] of Object.entries(tokens[group] ?? {})) fixed.push([varName(`${group}.${k}`), v]);
  }
  const dark = theme("dark");
  return [
    "/* Généré depuis design/tokens.json (S14.7) : ne pas modifier. */\n",
    block(":root", [...theme("light"), ...fixed, ["color-scheme", "light"]]),
    block(':root[data-theme="dark"]', [...dark, ["color-scheme", "dark"]]),
    `@media (prefers-color-scheme: dark) {\n${block(':root[data-theme="system"]', [...dark, ["color-scheme", "dark"]])}}\n`,
  ].join("\n");
}

/** Déclarations `@font-face` des polices embarquées ; `url(file)` donne l'adresse d'un fichier. */
export function fontFaces(tokens, url) {
  return Object.values(tokens.font ?? {})
    .map(
      (f) =>
        `@font-face {\n  font-family: "${f.family}";\n  src: url("${url(f.file)}") format("truetype");\n` +
        `  font-weight: 100 900;\n  font-display: swap;\n}\n`,
    )
    .join("\n");
}
