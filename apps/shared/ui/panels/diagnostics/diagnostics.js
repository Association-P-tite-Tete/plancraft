// Panneau Diagnostics (S21.1) : fonctions pures, testées sans interface.

/** Types de diagnostic, dans l'ordre du registre (REQ-02). */
export const TYPES = ["asbestos", "lead", "termites", "electrical", "gas", "dpe", "risks", "sanitation", "measurement"];

/** Clés de traduction des types, statuts et usages (écrites en entier pour le contrôle i18n). */
export const TYPE_KEYS = {
  asbestos: "diagnostic-type-asbestos",
  lead: "diagnostic-type-lead",
  termites: "diagnostic-type-termites",
  electrical: "diagnostic-type-electrical",
  gas: "diagnostic-type-gas",
  dpe: "diagnostic-type-dpe",
  risks: "diagnostic-type-risks",
  sanitation: "diagnostic-type-sanitation",
  measurement: "diagnostic-type-measurement",
};
const STATUS_KEYS = {
  valid: "diagnostic-status-valid",
  expiring_soon: "diagnostic-status-expiring-soon",
  expired: "diagnostic-status-expired",
  not_required: "diagnostic-status-not-required",
  unknown: "diagnostic-status-unknown",
};
export const USAGE_KEYS = { sale: "diagnostic-usage-sale", rental: "diagnostic-usage-rental" };

/** Clé de traduction d'un statut ; statut inconnu de l'interface : « validité inconnue ». */
export function statusKey(status) {
  return STATUS_KEYS[status] ?? STATUS_KEYS.unknown;
}

/** Statuts qui donnent une alerte sur le projet (REQ-04). */
export function isAlert(status) {
  return status === "expired" || status === "expiring_soon";
}

/** Date `AAAA-MM-JJ` saisie complète et existante au calendrier. */
export function validDate(s) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(s ?? "")) return false;
  const d = new Date(`${s}T00:00:00Z`);
  return !Number.isNaN(d.getTime()) && d.toISOString().slice(0, 10) === s;
}
