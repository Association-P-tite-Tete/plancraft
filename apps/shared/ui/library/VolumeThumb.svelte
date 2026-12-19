<script>
  // Vignette en volume d'un objet de la bibliothèque (S14.21) : PNG de 64 px en grille, 128 px
  // au survol, demandés à `library.thumbnail` sans bloquer la liste ; en attendant, la vignette
  // vectorielle de `library.list`.
  let { itemId, svg = "", load } = $props();
  let small = $state(null);
  let large = $state(null);
  let hover = $state(false);

  $effect(() => {
    let live = true;
    small = null;
    large = null;
    load(itemId, 64).then(
      (out) => live && out && (small = out.png_base64),
      () => {},
    );
    return () => (live = false);
  });

  function enter() {
    hover = true;
    if (!large) load(itemId, 128).then((out) => out && (large = out.png_base64), () => {});
  }

  const png = (b64) => `data:image/png;base64,${b64}`;
  let src = $derived(small ? png(small) : `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`);
</script>

<span
  class="thumb"
  data-thumb={itemId}
  data-volume={small ? "png" : "svg"}
  role="presentation"
  onmouseenter={enter}
  onmouseleave={() => (hover = false)}
>
  <img {src} alt="" width="64" height="64" />
  {#if hover && large}
    <img class="large" data-thumb-large src={png(large)} alt="" width="128" height="128" />
  {/if}
</span>

<style>
  .thumb { position: relative; display: inline-block; width: 64px; height: 64px; }
  .large {
    position: absolute;
    left: 50%;
    top: -32px;
    transform: translateX(-50%);
    z-index: 2;
    background: var(--surface-paper);
    border: 1px solid var(--line);
    border-radius: var(--radius-medium);
    pointer-events: none;
  }
</style>
