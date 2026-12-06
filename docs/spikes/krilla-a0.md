# Spike S00.9 — PDF A0 vectoriel avec krilla

Ticket #210 · Story `docs/stories/S00.9.md` · Code jetable : `spikes/krilla-a0/` (hors workspace).

## Décision

**krilla confirmé** (`krilla` 0.8.2, MIT OR Apache-2.0). Il écrit un plan A0 vectoriel, juste à
l'échelle, en quelques millisecondes, avec les polices incorporées et une variante PDF/A-2b.
Aucun repli nécessaire. Une règle pour le produit : **hachurer par traits réels rognés**, pas par
motif de remplissage PDF (voir plus bas).

![Aperçu du plan A0](../images/spikes/krilla-a0-apercu.png)

## Plan de test (REQ-01)

Logement de 10,00 × 9,00 m (90 m² hors tout) : murs extérieurs de 20 cm hachurés, cloisons de
10 cm, 5 baies, 5 portes avec débattement, 5 pièces avec nom et surface, cotes extérieures et
intérieures, échelle graphique, cartouche. Le même plan est dessiné au 1/50 et au 1/20 sur la
feuille A0 paysage (1 189 × 841 mm). Tout est vectoriel : le fichier ne contient aucune image.

## Résultats

| Critère | Résultat |
| --- | --- |
| REQ-01 plan A0 vectoriel | `pdfinfo` : A0 ; `pdfimages` : aucune image. 34 Kio (traits), 22 Kio (motif). |
| REQ-02 échelle 1/50 | Échelle graphique de 5 m rastérisée à 1 270 dpi : **100,00 mm** mesurés pour 100,0 attendus (écart 0,00 mm, tolérance 0,1). |
| REQ-03 temps | **2 à 6 ms** par plan (médiane sur 5 tours ; cible < 2 s). |
| REQ-04 trois lecteurs | poppler 24.02, MuPDF 1.23 et Ghostscript 10.02 : rendu sans erreur ni avertissement, rendus superposables (0,5 à 1,3 % de pixels différents à 50 dpi, dus à l'anticrénelage des traits fins ; Ghostscript n'anticrénèle pas). |
| REQ-05 PDF/A-2b | Le validateur intégré de krilla accepte la variante : il refuse d'écrire un PDF/A non conforme. Validation indépendante par **veraPDF** dans le job CI `spike-krilla-a0.yml`, résultat dans le résumé du job. |
| REQ-06 polices et symboles | DejaVu Sans incorporée en sous-ensemble (CID TrueType, Unicode). `pdftotext` retrouve é è ê à ç ô Œ œ « » ⌀ ² ³ ° ± ×. |

Les vérifications sont automatisées : `outils/verifier.py` (bibliothèque standard Python,
poppler, MuPDF, Ghostscript) et 4 tests Rust. MuPDF d'Ubuntu affiche un message de construction
(« ICC support is not available ») quel que soit le fichier ; il est ignoré explicitement, le PDF
ne contenant aucun espace ICC.

## Hachures : traits réels plutôt que motif PDF

La première version utilisait un motif de remplissage PDF (tiling pattern), plus léger. MuPDF
affiche alors des coutures entre les cellules du motif à l'écran (à gauche ci-dessous). Avec des
traits réels rognés par le contour du mur (à droite), le rendu est net partout, pour +12 Kio et
+3 ms sur ce plan. Les hachures sont calées sur une grille fixe de la page : les murs voisins
se raccordent.

![Motif contre traits dans MuPDF](../images/spikes/krilla-a0-motif-vs-traits-mupdf.png)

Rendu des traits réels dans MuPDF, poppler et Ghostscript (200 dpi) :

![Trois lecteurs](../images/spikes/krilla-a0-trois-lecteurs.png)

## Points notés pour S11.1 (mise en page)

- Coordonnées : krilla travaille en points, axe Y vers le bas. Une conversion modèle (mm, Y haut)
  vers papier par vue (origine, échelle) suffit. Épaisseurs de trait et tailles de texte en mm
  papier, indépendantes de l'échelle.
- Texte : `draw_text` fait une mise en forme simple (fonctionnalité `simple-text`). Pour centrer
  ou justifier, il faudra mesurer les avances de glyphes (le spike utilise une largeur approchée).
- Police libre (OFL) : le spike utilise DejaVu Sans, présente sur les machines de CI ; le produit
  embarquera les polices de l'interface (Inter, OFL).
- La variante PDF/A coûte +4 Kio (profil ICC et XMP) et aucun temps mesurable.

## Reproduire

```sh
cd spikes/krilla-a0
cargo test --release && cargo run --release     # écrit sortie/plan-a0*.pdf
python3 outils/verifier.py sortie/plan-a0.pdf sortie/captures
```

## Sources publiques

- krilla : https://crates.io/crates/krilla, https://github.com/LaurenzV/krilla
- PDF et PDF/A (ISO 32000, ISO 19005), présentations publiques : https://pdfa.org
- veraPDF : https://verapdf.org
- DejaVu : https://dejavu-fonts.github.io
