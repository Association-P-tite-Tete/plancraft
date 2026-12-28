// Fenêtre posée sur la page (`role="dialog"`, `tabindex="-1"`) : le clavier y entre à l'ouverture,
// n'en sort pas par Tab, et revient d'où il venait à la fermeture.

const REACHED = 'a[href], button, input, select, textarea, summary, [tabindex]:not([tabindex="-1"])';

/** Éléments de `node` que Tab atteint, dans l'ordre ; ceux d'un `fieldset` coupé n'en sont pas. */
function reached(node) {
  return [...node.querySelectorAll(REACHED)].filter((e) => !e.matches(":disabled") && e.tabIndex >= 0 && e.getClientRects().length > 0);
}

/** Fenêtres ouvertes, la dernière au-dessus : elle seule tient le clavier. */
const stack = [];

/** Une fenêtre est-elle posée par-dessus `node` ? */
export const covered = (node) => stack.length > 0 && !stack.at(-1).contains(node);

/** Action Svelte : `<div role="dialog" aria-modal="true" tabindex="-1" use:modal>`. */
export function modal(node) {
  const before = document.activeElement;
  stack.push(node);
  if (!node.contains(before)) node.focus({ preventScroll: true });

  function keydown(e) {
    if (stack.at(-1) !== node || e.key !== "Tab" || e.defaultPrevented) return;
    const all = reached(node);
    const at = document.activeElement;
    // Le clavier peut être sur la fenêtre ou son titre, que Tab n'atteint pas : seule compte la
    // présence d'un élément de la fenêtre plus loin dans le sens demandé.
    const beyond = e.shiftKey ? Node.DOCUMENT_POSITION_PRECEDING : Node.DOCUMENT_POSITION_FOLLOWING;
    if (node.contains(at) && all.some((x) => at.compareDocumentPosition(x) & beyond)) return;
    e.preventDefault();
    (e.shiftKey ? all.at(-1) : all[0])?.focus();
  }

  // Sur la page : un clic dans le vide a pu sortir le clavier de la fenêtre.
  document.addEventListener("keydown", keydown);
  return {
    destroy() {
      stack.splice(stack.indexOf(node), 1);
      document.removeEventListener("keydown", keydown);
      if (before?.isConnected) before.focus({ preventScroll: true });
    },
  };
}
