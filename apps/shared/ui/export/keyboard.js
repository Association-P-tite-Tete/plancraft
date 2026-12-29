// Clavier et double clic des fenêtres Imprimer et Exporter (S24.16).
import { tick } from "svelte";
import { covered } from "../a11y/modal.js";

/** Le clavier entre dans la fenêtre par son titre, si rien d'autre ne le tient. */
export async function takeFocus(title) {
  // L'élément qui a ouvert la fenêtre (le lien vers Imprimer) a pu partir avec la précédente.
  await tick();
  const at = document.activeElement;
  if (!at || at === document.body || !at.isConnected) title?.focus();
}

/** Échap ferme la fenêtre qui contient `title`, sauf pendant un export (`busy`). */
export function dismiss(e, title, busy, close) {
  if (e.key !== "Escape" || e.defaultPrevented || busy || covered(title)) return;
  e.preventDefault();
  close();
}

/** Faux pour le second clic d'un double clic : « Fermer » prend la place de « Imprimer », et ce
 *  clic-là fermerait la fenêtre avant qu'on ait lu la fin. */
export const pressedOnce = (e) => e.detail < 2;

/** Action Svelte : « Annuler » prend le clavier dès qu'il paraît, le bouton du départ étant coupé. La
 *  touche encore enfoncée depuis ce bouton-là n'annule rien. */
export function focused(node) {
  node.addEventListener("keydown", (e) => {
    if (e.repeat && (e.key === "Enter" || e.key === " ")) e.preventDefault();
  });
  node.focus();
}
