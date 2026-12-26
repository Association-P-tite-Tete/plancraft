<script>
  // Champ de texte en place (S24.10/REQ-09, REQ-12) : pose d'un texte ou édition après un
  // double-clic. Entrée valide, Maj+Entrée va à la ligne, Échap abandonne. L'application décide
  // quoi faire du texte (vide : pose abandonnée, REQ-14).
  import { onMount } from "svelte";

  let { value = "", t, submit, cancel } = $props();
  let input = $state();

  onMount(() => {
    input.value = value;
    input.focus();
    input.select();
  });

  // La saisie ne part pas vers les raccourcis de la vue.
  function keydown(e) {
    e.stopPropagation();
    // Entrée d'une saisie composée (IME) : elle choisit un caractère, elle ne valide pas.
    if (e.isComposing) return;
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      submit(input.value);
    } else if (e.key === "Escape") {
      e.preventDefault();
      cancel();
    }
  }
</script>

<textarea bind:this={input} rows="1" class="inline-text" data-inline-text aria-label={t("dimension-hint-text")} placeholder={t("dimension-hint-text")} onkeydown={keydown}></textarea>

<style>
  .inline-text {
    font: inherit;
    min-width: 12em;
    padding: 2px 6px;
    resize: none;
    color: var(--ink, inherit);
    background: var(--paper);
    border: 1px solid var(--trade-dimensions, var(--accent));
    border-radius: var(--radius-medium);
  }
</style>
