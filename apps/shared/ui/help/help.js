// Aide contextuelle (S25.4) : fonctions pures du panneau Aide et de la touche F1.

/** Site du guide publié en ligne (même valeur que `help::ONLINE` côté Rust). */
export const ONLINE = "https://plancraft.ptitetete.org/";

/** Page d'accueil du guide. */
export const INDEX = "guide.index";

/** Vrai pour une adresse du guide publié sur le site du projet (REQ-08). */
export function isGuideUrl(url) {
  return typeof url === "string" && url.startsWith(ONLINE);
}

/**
 * Panneau qui a le focus pour F1 (REQ-02) : panneau déclaré qui contient l'élément actif, sinon
 * la zone de la fenêtre (`toolbar`, `rail`, `status`…), sinon rien.
 */
export function focusedPanel(el, area = null) {
  const host = el?.closest?.("[data-panel-id]");
  return host?.dataset?.panelId ?? area ?? null;
}

/**
 * Cible d'un lien de page d'aide : `{ help }` pour un lien interne `help:<help_id>`,
 * `{ url }` pour le guide en ligne, sinon `null` (lien ignoré).
 */
export function linkTarget(href) {
  if (typeof href !== "string") return null;
  if (href.startsWith("help:")) {
    const id = href.slice(5).split("#")[0];
    return id ? { help: id } : null;
  }
  return isGuideUrl(href) ? { url: href } : null;
}

/** Historique de navigation du panneau : page ajoutée sauf si c'est déjà la dernière. */
export function visit(history, id) {
  return history.at(-1) === id ? history : [...history, id];
}

/** Retour à la page précédente : `{ history, id }`, `id` nul s'il n'y en a pas. */
export function back(history) {
  if (history.length < 2) return { history, id: null };
  const h = history.slice(0, -1);
  return { history: h, id: h.at(-1) };
}
