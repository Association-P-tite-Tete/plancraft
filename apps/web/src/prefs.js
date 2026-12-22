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
