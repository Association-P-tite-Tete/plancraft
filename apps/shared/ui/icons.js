// Jeu d'icônes (S14.8) : chargement par identifiant du manifeste `assets/icons/manifest.json`.
// Les SVG sont insérés dans le document (pas en image) pour que l'encre suive le thème (REQ-07).
import manifest from "../../../assets/icons/manifest.json";

const files = import.meta.glob("../../../assets/icons/*/*.svg", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Encre des dessins, remplacée par la couleur courante (jeton `ink` du thème). */
export const INK = manifest.ink;
const INK_RE = new RegExp(INK.replace("#", "#?"), "gi");

/** Icône de repli : carré tireté à l'encre du thème (REQ-02). */
export const FALLBACK =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none" data-fallback>' +
  '<rect x="5" y="5" width="22" height="22" rx="3" stroke="currentColor" stroke-width="2" stroke-dasharray="4 3"/>' +
  '<path d="M12 12L20 20M20 12L12 20" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>';

const byId = new Map(manifest.icons.map((entry) => [entry.id, entry]));

/** Entrée du manifeste, ou `undefined`. */
export function entry(id) {
  return byId.get(id);
}

/** Identifiants du manifeste, dans son ordre. */
export function ids() {
  return manifest.icons.map((e) => e.id);
}

/** Clé de traduction du nom accessible (REQ-09), jamais `label_fr`. */
export function nameKey(id) {
  return `icon-${id}-name`;
}

/** Dessin à insérer : l'encre devient `currentColor`, l'accent est gardé (REQ-07). */
export function markup(id, warn = console.warn) {
  const e = byId.get(id);
  const raw = e && files[`../../../assets/icons/${e.file}`];
  if (!raw) {
    warn(`icône inconnue : « ${id} », icône de repli affichée`);
    return FALLBACK;
  }
  return raw.replace(INK_RE, "currentColor");
}
