<script>
  // Bandeau de mise à jour (S25.8), au-dessus de la barre d'état. Aucune règle ici : l'application
  // cherche la version, contrôle la signature et n'installe qu'au clic sur Installer.
  let { update, t, act } = $props();
  const TEXT = { checking: "update-checking", up_to_date: "update-up-to-date" };
  let text = $derived(
    update.error ?? t(TEXT[update.state] ?? `update-${update.state}`, { version: update.version ?? "" }),
  );
</script>

<section class="update-band" aria-label={t("update-band")} data-update={update.state}>
  <span class="text" class:error={update.error} role="status" title={text}>{text}</span>
  {#if update.state === "available"}
    {#if update.can_install}
      <button type="button" class="main" data-update-install onclick={() => act("update_install")}>{t("update-action-install")}</button>
    {/if}
    <button type="button" data-update-notes onclick={() => act("update_notes")}>{t("update-action-notes")}</button>
    <button type="button" data-update-later onclick={() => act("update_later")}>{t("update-action-later")}</button>
  {:else if update.state === "restart"}
    <button type="button" class="main" data-update-restart onclick={() => act("update_restart")}>{t("update-action-restart")}</button>
    <button type="button" data-update-later onclick={() => act("update_later")}>{t("update-action-later")}</button>
  {:else if update.state === "up_to_date" || update.state === "failed"}
    <button type="button" data-update-later onclick={() => act("update_later")}>{t("update-action-close")}</button>
  {/if}
</section>

<style>
  /* 40 px au texte normal : `BAND_HEIGHT` de plancraft-desktop. */
  .update-band {
    display: flex;
    align-items: center;
    gap: var(--space-m);
    height: 3.077rem;
    padding: 0 10px;
    background: var(--surface-panel);
    border-top: 2px solid var(--accent);
    white-space: nowrap;
  }
  .text { flex: 0 1 auto; min-width: 0; margin: 0; overflow: hidden; text-overflow: ellipsis; }
  button { flex: none; }
  .main { font-weight: 600; border-color: var(--accent); }
  :global(.update-band + .panel) { height: calc(100% - 3.077rem); }
</style>
