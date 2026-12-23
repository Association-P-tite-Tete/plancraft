// Panneau Conformité (S24.13) : mise en forme seule. Résultats, gravités, valeurs et limites
// viennent de `checks.run` ; explications de `rules.explain` (INV-7 : aucun seuil ici).

/** Vue plan de l'application, cadrée sur les objets d'un résultat (REQ-09). */
export const PLAN_VIEW = "plan";

/** Gravités, de la plus forte à la plus faible (REQ-08). */
export const SEVERITIES = ["error", "warning", "advice"];

/** Groupes par gravité, avec leur compte, sans groupe vide. */
export function bySeverity(findings = []) {
  return SEVERITIES.map((severity) => {
    const items = findings.filter((f) => f.severity === severity);
    return { severity, count: items.length, items };
  }).filter((g) => g.count);
}

/** Message traduit d'un résultat, avec ses paramètres. */
export function message(t, f) {
  return t(f.message_key, { ...(f.params ?? {}) });
}

/** Clé de traduction d'une source (`stair.check` → `checks-source-stair`). */
export function sourceKey(source) {
  return `checks-source-${source.split(".")[0]}`;
}

/**
 * Limite le rythme d'un appel (REQ-12) : au plus un appel par `ms` ; une demande faite pendant
 * l'attente est regroupée en un seul appel à la fin de l'intervalle.
 */
export function throttle(fn, ms = 1000, now = () => Date.now(), later = (f, d) => setTimeout(f, d)) {
  let last = -Infinity;
  let pending = false;
  return function request() {
    if (pending) return;
    const wait = last + ms - now();
    if (wait <= 0) {
      last = now();
      fn();
      return;
    }
    pending = true;
    later(() => {
      pending = false;
      last = now();
      fn();
    }, wait);
  };
}
