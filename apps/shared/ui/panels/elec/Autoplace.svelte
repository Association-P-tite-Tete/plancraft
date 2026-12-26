<script>
  // « Compléter l'électricité » (S08.6) : propose par `elec.autoplace` les appareils qui manquent
  // sur le niveau affiché. La pose est une proposition (`proposal.create`) : les appareils se
  // voient en tireté sur le plan, et le bandeau de proposition valide ou rejette. Aucune règle
  // ici (INV-1, INV-7) ; le même bouton sert au panneau Tableau et au panneau Conformité.
  import { api } from "../../../../desktop/ui/src/lib/api.js";

  let { app, t } = $props();

  let busy = $state(false);
  let notices = $state([]);
  let error = $state(null);
  // Proposition faite ici : une nouvelle demande la remplace.
  let proposed = null;

  // Sans règle ou sans place, « rien à proposer » serait faux.
  const BLOCKING = ["insufficient_wall_space", "rule_missing_for_country"];
  // Même réserve que le panneau Conformité pour des règles non relues.
  const text = (w) => (w.code === "rule_unverified" ? t("checks-elec-rule-unverified") : t(w.message_key, w.params));

  async function discard(id) {
    try {
      await api.call("proposal.discard", { proposal_id: id });
    } catch {
      /* déjà validée ou rejetée */
    }
  }

  async function complete() {
    if (busy) return;
    busy = true;
    error = null;
    notices = [];
    try {
      if (proposed) await discard(proposed);
      proposed = null;
      // L'aperçu ne montre que le niveau affiché : la pose s'y limite.
      const level = app.status.level_id;
      const { rooms } = await api.call("room.list", { ...(level ? { level_id: level } : {}), phase: "project" });
      if (!rooms.length) {
        notices = [t("panel-elec-autoplace-no-room")];
        return;
      }
      const out = await api.call("proposal.create", {
        title: t("panel-elec-autoplace"),
        steps: [{ command: "elec.autoplace", input: { room_ids: rooms.map((r) => r.room_id) } }],
      });
      const { placed, warnings } = out.results[0];
      if (placed.length) {
        proposed = out.proposal_id;
        notices = [t("panel-elec-autoplace-proposed", { count: placed.length })];
      } else {
        await discard(out.proposal_id);
        if (!warnings.some((w) => BLOCKING.includes(w.code))) notices = [t("panel-elec-autoplace-none")];
      }
      notices = [...notices, ...warnings.map(text)];
    } catch (e) {
      error = e?.message ?? String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="autoplace">
  <button type="button" data-elec-autoplace disabled={busy} title={t("panel-elec-autoplace-hint")} onclick={complete}>
    {t("panel-elec-autoplace")}
  </button>
  {#each notices as n (n)}<p role="status">{n}</p>{/each}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .autoplace { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; }
  p { margin: 0; font-size: 0.846rem; color: var(--muted); }
  .error { color: var(--warn); }
</style>
