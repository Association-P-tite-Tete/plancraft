// Greffon Vite (S14.7/REQ-02) : `import "virtual:plancraft-tokens.css"` donne les variables de style
// et les polices embarquées, régénérées à chaque construction depuis design/tokens.json.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import { toCss, fontFaces } from "./tokens.js";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
export const TOKENS_FILE = resolve(ROOT, "design/tokens.json");
const ID = "virtual:plancraft-tokens.css";
// Identifiant résolu en `.css` : Vite le traite comme une feuille de style (url() des polices).
const RESOLVED = resolve(ROOT, "design/plancraft-tokens.css");

export function css(file = TOKENS_FILE) {
  const tokens = JSON.parse(readFileSync(file, "utf8"));
  return fontFaces(tokens, (f) => resolve(ROOT, f).replaceAll("\\", "/")) + "\n" + toCss(tokens);
}

export default function plancraftTokens() {
  return {
    name: "plancraft-tokens",
    resolveId(id) {
      return id === ID ? RESOLVED : null;
    },
    load(id) {
      if (id !== RESOLVED) return null;
      this.addWatchFile(TOKENS_FILE);
      return css();
    },
  };
}
