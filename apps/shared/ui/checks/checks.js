// Panneau Conformité (S24.13) : mise en forme seule. Résultats, gravités, valeurs et limites
// viennent de `checks.run` ; explications de `rules.explain` (INV-7 : aucun seuil ici).

/** Vue plan de l'application, cadrée sur les objets d'un résultat (REQ-09). */
export const PLAN_VIEW = "plan";

/** Profils réglementaires d'un projet (`project.regulatory.set`), libellés `profile-…`. */
export const PROFILES = ["new_sale", "new_own", "renovation", "rental"];

/** Gravités, de la plus forte à la plus faible (REQ-08). */
export const SEVERITIES = ["error", "warning", "advice"];

/** Groupes par gravité, avec leur compte, sans groupe vide. */
export function bySeverity(findings = []) {
  return SEVERITIES.map((severity) => {
    const items = findings.filter((f) => f.severity === severity);
    return { severity, count: items.length, items };
  }).filter((g) => g.count);
}

/**
 * Message traduit d'un résultat, avec ses paramètres. Ceux de `rules.check` (`finding-…`) sont
 * génériques : propriété nommée, valeur et limite avec leur unité dans la langue.
 */
export function message(t, f, lang = "fr") {
  const p = { ...(f.params ?? {}) };
  if (f.message_key?.startsWith("finding-")) {
    const key = `finding-property-${String(p.property).replaceAll("_", "-")}`;
    const name = t(key);
    if (name !== key) p.property = name;
    for (const k of ["value", "limit"]) {
      if (typeof p[k] !== "number") continue;
      const n = new Intl.NumberFormat(lang, { maximumFractionDigits: p.unit === "mm" ? 1 : 2 }).format(p[k]);
      p[k] = p.unit ? `${n} ${UNITS[p.unit] ?? p.unit}` : n;
    }
  } else if (f.message_key?.startsWith("elec-check-")) {
    // Unités écrites dans les messages : seuls les nombres suivent la langue (« 1,5 mm² »).
    const n = new Intl.NumberFormat(lang, { maximumFractionDigits: 2 });
    for (const k of ["value", "limit"]) if (typeof p[k] === "number") p[k] = n.format(p[k]);
  }
  return t(f.message_key, p);
}

/** Clé de traduction d'une source (`stair.check` → `checks-source-stair`). */
export function sourceKey(source) {
  return `checks-source-${source.split(".")[0]}`;
}

/**
 * Clé d'un avertissement de `checks.run` : général (`checks-profile-missing`), ou repris d'un
 * contrôle (`rule_unverified` d'`elec.check` → `checks-elec-rule-unverified`).
 */
export function warningKey(w) {
  const domain = w.source ? `${w.source.split(".")[0]}-` : "";
  return `checks-${domain}${w.code.replaceAll("_", "-")}`;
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

const UNITS = { m2: "m²", m3: "m³", mm: "mm" };

/** Mesure de `decency.check` dans sa langue (INV-8) : deux décimales en m² et m³, mm entiers. */
export function measure(value, unit, lang = "fr") {
  const digits = unit === "mm" ? 0 : 2;
  const n = new Intl.NumberFormat(lang, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  return `${n.format(value)} ${UNITS[unit] ?? unit}`;
}

/**
 * Avertissements de `decency.check` traduits ; sans règle de décence, texte propre au contrôle.
 * Ceux qui visent des pièces tiennent sur une ligne par code, avec le nom des pièces.
 */
export function decencyWarnings(t, report) {
  const out = [];
  const byCode = new Map();
  for (const w of report?.warnings ?? []) {
    const text =
      w.code === "rule_missing_for_country" && !report.thresholds
        ? t("panel-decency-no-rule")
        : t(`warning-${w.code.replaceAll("_", "-")}`, { rule_id: w.rule_id ?? "" });
    if (!w.room_id) {
      out.push({ ...w, text });
    } else if (byCode.has(w.code)) {
      byCode.get(w.code).names.push(w.name);
    } else {
      const line = { code: w.code, text, names: [w.name] };
      byCode.set(w.code, line);
      out.push(line);
    }
  }
  return out.map(({ names, ...w }) => (names ? { ...w, text: `${w.text} (${names.join(", ")})` } : w));
}
