// Panneau Assistant (S14.25) : mise en forme des saisies et des échecs, sans règle métier.

// Causes d'échec qui ont leur titre et leur action (`assistant-fail-*`).
const REASONS = ["auth", "billing", "network", "rate_limited", "model", "context"];

/** Entrée de `assistant.test` et `assistant.configure` : une saisie vide n'est pas envoyée. */
export function request({ provider, address, key, model }) {
  const input = { provider, model: model.trim() || "auto" };
  if (provider === "custom") input.base_url = address.trim();
  if (key.trim()) input.api_key = key.trim();
  return input;
}

/** Échec à montrer : cause et action connues, sinon message de l'application ; rien après une annulation. */
export function failure(e) {
  if (e?.code === "cancelled") return null;
  if (e?.code === "assistant_failed") {
    return { code: e.code, reason: REASONS.includes(e.reason) ? e.reason : "provider" };
  }
  return { code: e?.code ?? "error", message: e?.message ?? String(e) };
}

/** Premier modèle qui ne se dit pas incapable d'outils. */
export const usable = (models) => models.find((m) => m.tools !== false) ?? null;

/** Taille en gigaoctets, une décimale. */
export const gigabytes = (bytes) => Math.max(0.1, Math.round(bytes / 1e8) / 10);
