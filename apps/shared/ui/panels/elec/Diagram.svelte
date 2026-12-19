<script>
  // Schéma unifilaire d'un tableau (S24.8/REQ-12), dessiné depuis la sortie vectorielle de
  // `elec.panel.diagram` (mm papier, y vers le haut, retourné pour le SVG) : sans rendu GPU,
  // donc le même dans le bureau et le navigateur.
  import { svgDiagram } from "./elec.js";
  let { diagram, title } = $props();
  let svg = $derived(svgDiagram(diagram));
</script>

<svg viewBox={svg.viewBox} role="img" aria-label={title} data-elec-svg>
  {#each svg.lines as l, i (i)}
    <line x1={l.x1} y1={l.y1} x2={l.x2} y2={l.y2} />
  {/each}
  {#each svg.texts as tx, i (i)}
    <text x={tx.x} y={tx.y} font-size={tx.size}>{tx.text}</text>
  {/each}
</svg>

<style>
  svg { width: 100%; height: auto; background: var(--paper, #fff); }
  line { stroke: var(--ink, #15202b); stroke-width: 0.25; }
  text { fill: var(--ink, #15202b); font-family: var(--font-body, sans-serif); }
</style>
