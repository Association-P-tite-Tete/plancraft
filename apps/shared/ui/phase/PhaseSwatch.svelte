<script>
  // Échantillon d'un état de phase (S14.12) : trait, aplat et hachure tels que dans la vue.
  // Couleurs lues dans le code graphique du projet (`phase.style`, à défaut le pack du pays) ;
  // une couleur trop claire pour un trait (jaune du démoli) garde un contour à l'encre.
  let { look, width = 24, height = 12 } = $props();
  const dashes = { solid: undefined, dashed: "4 2", dotted: "1 2" };
  let stroke = $derived(look.ink_outline ? "var(--ink)" : look.color);
  let id = $derived(`hatch-${look.state}`);
</script>

<svg
  class="swatch"
  data-swatch={look.state}
  data-line={look.line}
  data-hatch={look.hatch}
  viewBox="0 0 {width} {height}"
  {width}
  {height}
  aria-hidden="true"
>
  {#if look.hatch === "diagonal" || look.hatch === "cross"}
    <defs>
      <pattern {id} width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
        <line x1="0" y1="0" x2="0" y2="4" stroke={look.color} stroke-width="1.2" />
        {#if look.hatch === "cross"}<line x1="0" y1="0" x2="4" y2="0" stroke={look.color} stroke-width="1.2" />{/if}
      </pattern>
    </defs>
  {/if}
  <rect
    x="1"
    y="1"
    width={width - 2}
    height={height - 2}
    fill={look.hatch === "solid" ? look.color : look.hatch === "none" ? "none" : `url(#${id})`}
    fill-opacity={look.hatch === "solid" ? 0.3 : 1}
    stroke={stroke}
    stroke-width="2"
    stroke-dasharray={dashes[look.line]}
  />
</svg>

<style>
  .swatch { flex: none; vertical-align: middle; }
</style>
