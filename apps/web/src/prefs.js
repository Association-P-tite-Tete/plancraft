// Préférences de l'application dans le navigateur (S25.2/REQ-12) : le texte de
// `preferences/app.json` est gardé dans le stockage local de l'origine. Rien ne quitte la machine.

const KEY = "plancraft.preferences";

/** Préférences gardées, ou `null`. */
export function load() {
  try {
    return globalThis.localStorage?.getItem(KEY) ?? null;
  } catch {
    return null;
  }
}

/** Garde `json` (texte de `preferences/app.json`) ; `null` : rien à garder. */
export function save(json) {
  if (typeof json !== "string") return;
  try {
    globalThis.localStorage?.setItem(KEY, json);
  } catch {
    // Stockage refusé (navigation privée) : préférences de la session seulement.
  }
}

// Projets récents du navigateur (S25.1/REQ-13) : liste et vignettes du stockage de
// l'application (`preferences/recent*`), gardées dans le stockage local de l'origine, avec les
// onglets de vues et les filtres du plan de chaque projet (`ui/tabs/*`, S24.21/REQ-09) et la
// disposition des panneaux (`ui/layout*`, S14.15/REQ-02).
const RECENT = "plancraft.recent";

/** Récents gardés (`{clé: base64}`), ou `null`. */
export function loadRecent() {
  try {
    const text = globalThis.localStorage?.getItem(RECENT);
    return text ? JSON.parse(text) : null;
  } catch {
    return null;
  }
}

/** Garde les récents (`{clé: base64}`). */
export function saveRecent(entries) {
  if (!entries || typeof entries !== "object") return;
  try {
    globalThis.localStorage?.setItem(RECENT, JSON.stringify(entries));
  } catch {
    // Stockage refusé ou plein : récents de la session seulement.
  }
}
