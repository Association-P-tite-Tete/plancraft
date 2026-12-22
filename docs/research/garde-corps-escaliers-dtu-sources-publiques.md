# Garde-corps, escaliers et DTU : sources publiques (S18.6)

Relevé du 2026-12-19. Aucune norme AFNOR n'a été lue (opposition de l'éditeur au traitement par une
IA) : les valeurs viennent de textes officiels relayés par des sites publics, de guides
d'organismes et de fabricants, et des fiches descriptives du catalogue AFNOR. Les règles restent
`unverified` jusqu'à la relecture de Cédric sur ses propres textes.

## Garde-corps

| Règle | Valeurs | Texte | Sources consultées | Confiance |
| --- | --- | --- | --- | --- |
| `fr.safety.guardrail_height` | 1000 mm ; 800 mm si épaisseur > 500 mm | CCH R111-15 puis R134-59 (décret 2021-872, 1er juillet 2021) | [Service Public F481](https://www.service-public.gouv.fr/particuliers/vosdroits/F481), guide CAPEB « Protection des chutes » (2022), fiche AQC A01 | bonne |
| `fr.safety.window_guard` | appui < 900 mm : protection jusqu'à 1000 mm | CCH R134-59 | Service Public F481, guide CAPEB | bonne |
| `fr.construction.guardrail_gaps` (1988) | 110 mm jusqu'à 450 mm, 180 mm au-dessus | NF P01-012 juillet 1988 (volontaire) | guides Kordo et Horizal, webinaire Apave/CAPEB 2024 | faible |
| `fr.construction.guardrail_gaps` (2024) | T1 110 mm de 0 à 800 mm, T2 180 mm au-dessus, T3 50 mm de 0 à 600 mm, zone basse 600 mm, lisses ≤ 50 mm | NF P01-012 novembre 2024, applicable au 1er juin 2025 | [AFNOR](https://www.afnor.org/en/news/health-and-safety-at-work/guardrail-standard-better-protect-children/), [construires.fr](https://www.construires.fr/norme-garde-corps-2026-nf-p01-012/), FFB (16 septembre 2025) | faible |

Écarts relevés : AFNOR parle d'ouvertures « ramenées à 11 cm » sans préciser la hauteur ;
construires.fr garde 18 cm au-dessus de 80 cm. La « zone de stationnement précaire » n'est définie
par aucune source publique trouvée. Le sens de mesure des vides (horizontal ou vertical) diverge
selon les guides.

## Escaliers

| Règle | Valeurs | Nature | Sources | Confiance |
| --- | --- | --- | --- | --- |
| `fr.stairs.blondel` | 600 à 640 mm | règle de l'art | calepin FCBA « escalier en bois » (2018), guides | bonne |
| `fr.stairs.riser_height` | 175 mm visés, 200 mm maximum | règle de l'art | guides de distributeurs (16 à 21 cm) | moyenne |
| `fr.stairs.headroom` | 1900 mm | règle de l'art | calepin FCBA (1,90 m mini, 2,10 m conseillés) | bonne |
| `fr.stairs.new_dwelling` | largeur 800, marche ≤ 180, giron ≥ 240, une main courante | arrêté du 24 décembre 2015, art. 12 (logements) | note DDT de l'Ain (2016), cabinet d'avocats (2026), tableau DDT | moyenne |

Le maximum de confort de 200 mm dépasse les 180 mm imposés à un logement neuf : à trancher par
Cédric. L'article de l'arrêté propre aux maisons individuelles reste à identifier.

## DTU retenus (REQ-03)

| DTU | Édition relevée | Règles PlanCraft qui s'en servent | Story consommatrice |
| --- | --- | --- | --- |
| NF DTU 20.1 maçonnerie | juillet 2020 (fiche professionnelle) | aucune pour l'instant | S03.x murs |
| NF DTU 25.41 plaques de plâtre | février 2022 (catalogue AFNOR) | aucune pour l'instant | S03.3 cloisons |
| NF DTU 36.5 fenêtres et portes | avril 2010, P1-1 (catalogue AFNOR) | aucune pour l'instant | S03.4, S03.5 |
| NF DTU 40.x couvertures | à relever (une partie par matériau) | aucune | E05 toitures |
| NF DTU 52.1 / 52.2 carrelage | à relever (52.1 de 2010 annulée) | aucune | S04.5 calepinage |
| NF DTU 60.11 plomberie | août 2013 (catalogue AFNOR) | `fr.plumbing.waste_slope`, `fr.plumbing.waste_diameter` | S09.2 |
| NF DTU 68.3 ventilation | avril 2017 (catalogue AFNOR) | aucune pour l'instant | E09 |

Ces éditions sont saisies dans `fr.construction.dtu_editions` ; les valeurs des DTU eux-mêmes ne
sont pas reprises tant qu'aucune story ne les consomme.

## Document de relecture

Fiche par règle, la moins sûre en tête : `relecture-garde-corps-escaliers-dtu-s18-6.pdf` (fichiers du
projet). Cédric coche « juste » ou corrige ; les règles justes passent en `verified` avec son nom et
la date (REQ-07).
