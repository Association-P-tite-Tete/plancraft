<script>
  // Tête du volet bas du téléphone (S14.18) : son titre, ses deux hauteurs, fermer.
  import Icon from "../../Icon.svelte";
  import { titleKey } from "./phone.js";

  let { sheet, tall, t, resize, close } = $props();
</script>

<div class="head" data-sheet-head={sheet}>
  <h2>{t(titleKey(sheet))}</h2>
  <button type="button" class:tall data-sheet-size aria-expanded={tall} aria-label={t(tall ? "nav-sheet-reduce" : "nav-sheet-enlarge")} title={t(tall ? "nav-sheet-reduce" : "nav-sheet-enlarge")} onclick={resize}>
    <Icon id="chev" size={18} />
  </button>
  <button type="button" data-sheet-close aria-label={t("panel-close")} title={t("panel-close")} onclick={close}><Icon id="close" size={16} /></button>
</div>

<style>
  .head { display: flex; align-items: center; gap: var(--space-s); padding: 0 var(--space-s) 0 var(--space-l); border-top: 1px solid var(--line); background: var(--surface-panel); }
  h2 { flex: 1; min-width: 0; margin: 0; font-size: 1.077rem; }
  button { justify-content: center; border: 0; background: none; }
  button :global(.icon) { transform: rotate(-90deg); }
  .tall :global(.icon) { transform: rotate(90deg); }
</style>
