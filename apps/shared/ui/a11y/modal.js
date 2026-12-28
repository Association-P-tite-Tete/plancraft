// Fenêtre posée sur la page (`role="dialog"`, `tabindex="-1"`) : le clavier y entre à l'ouverture,
// n'en sort pas par Tab, et revient d'où il venait à la fermeture.

const REACHED = 'a[href], button, input, select, textarea, summary, [tabindex]:not([tabindex="-1"])';

/** Éléments de `node` que Tab atteint, dans l'ordre. */
function reached(node) {
  return [...node.querySelectorAll(REACHED)].filter((e) => !e.disabled && e.tabIndex >= 0 && e.getClientRects().length > 0);
}

/** Action Svelte : `<div role="dialog" aria-modal="true" tabindex="-1" use:modal>`. */
export function modal(node) {
  const before = document.activeElement;
  if (!node.contains(before)) node.focus({ preventScroll: true });

  function keydown(e) {
    if (e.key !== "Tab" || e.defaultPrevented) return;
    const all = reached(node);
    const at = document.activeElement;
    const edge = e.shiftKey ? all[0] : all.at(-1);
    if (at !== edge && at !== node && node.contains(at)) return;
    if (at === node && !e.shiftKey && all.length) return;
    e.preventDefault();
    (e.shiftKey ? all.at(-1) : all[0])?.focus();
  }

  // Sur la page : un clic dans le vide a pu sortir le clavier de la fenêtre.
  document.addEventListener("keydown", keydown);
  return {
    destroy() {
      document.removeEventListener("keydown", keydown);
      if (before?.isConnected) before.focus({ preventScroll: true });
    },
  };
}
