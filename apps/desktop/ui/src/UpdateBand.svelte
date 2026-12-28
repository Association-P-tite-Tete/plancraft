<script>
  // Bandeau de mise à jour (S25.8), au-dessus de la barre d'état. Aucune règle ici : l'application
  // cherche la version, contrôle la signature et n'installe qu'au clic sur Installer.
  let { update, t, act } = $props();
  const TEXT = { checking: "update-checking", up_to_date: "update-up-to-date" };
  let text = $derived(
    !update ? "" : update.error ?? t(TEXT[update.state] ?? `update-${update.state}`, { version: update.version ?? "" }),
  );
</script>

<!-- Toujours là : un lecteur d'écran n'annonce que ce qui change dans une zone déjà connue. -->
<p class="announce" role="status" data-update-announce>{text}</p>
{#if update}
  <section class="update-band" aria-label={t("update-band")} data-update={update.state}>
    <span class="text" class:error={update.error} title={text}>{text}</span>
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
{/if}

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
  }
  /* Une raison de refus est longue : deux lignes dans la même hauteur. */
  .text {
    flex: 0 1 auto; min-width: 0; margin: 0; overflow: hidden; line-height: 1.25;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2;
  }
  .announce {
    position: absolute; width: 1px; height: 1px; margin: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap;
  }
  button { flex: none; white-space: nowrap; }
  .main { font-weight: 600; border-color: var(--accent); }
  :global(.update-band + .panel) { height: calc(100% - 3.077rem); }
</style>
