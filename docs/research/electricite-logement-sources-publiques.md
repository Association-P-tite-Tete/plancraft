# Électricité du logement : valeurs tirées de sources publiques

Valeurs de départ pour les règles électriques du référentiel (S18.5), relevées le 2026-12-05 dans des
guides publics de fabricants, de fournisseurs d'énergie et de sites spécialisés. **Aucune valeur ne
vient du texte de la norme NF C 15-100**, qui est protégé et dont l'éditeur s'oppose au traitement par
IA. Toutes les règles qui en découlent sont saisies `unverified` ; Thomas les contrôle sur sa norme
et donne la référence d'article, puis elles passent en `verified` (S18.5, REQ-07).

Édition visée : NF C 15-100 de 2002 et amendements (partie 7-771, logement). La série 2024
(NF C 15-100-10 pour le logement) est signalée là où les sources indiquent un changement.

## Par pièce (minimums)

| Pièce | Prises 16 A | Éclairage | Sources | Accord |
| --- | --- | --- | --- | --- |
| Séjour ≤ 28 m² | 1 par tranche de 4 m², minimum 5 | 1 point | Promotelec (brochure 2015, via résumé), ENGIE, Selectra | concordant |
| Séjour > 28 m² | 7 minimum | 1 point | Selectra, euroutillage, circuia | divergent (une source donne 9) |
| Chambre | 3 | 1 point | Selectra, verifelec, circuia | concordant |
| Cuisine > 4 m² | 6, dont 4 au-dessus du plan de travail | 1 point | Selectra, izi by EDF | divergent (une source : 4 au-dessus du plan, total non donné) |
| Autre pièce > 4 m² (hors WC) | 1 | 1 point | Legrand | une source |
| WC | 0 ou 1 | 1 point | sources contradictoires | à trancher |
| Entrée, couloir | à confirmer | 1 point par entrée | 123elec | une source |
| Salle d'eau, cellier, garage | non trouvé | garage non attenant non concerné | — | à fournir |

## Circuits spécialisés

| Circuit | Section cuivre | Disjoncteur | Sources |
| --- | --- | --- | --- |
| Plaque ou cuisinière (monophasé) | 6 mm² | 32 A | schema-electrique.net, calculpro, Selectra, OoTravaux |
| Lave-linge, lave-vaisselle, four, sèche-linge, congélateur | 2,5 mm² | 20 A | elenco, domindo |
| Chauffe-eau | 2,5 mm² | 20 A | domindo |
| Nombre minimal de circuits spécialisés | 4 en plus de la cuisson (à confirmer) | — | Selectra |

## Circuits et protections

| Règle | Valeur | Sources | Accord |
| --- | --- | --- | --- |
| Correspondance section / calibre | 1,5 mm² → 16 A ; 2,5 mm² → 20 A ; 4 mm² → 25 A ; 6 mm² → 32 A | circuia, elenco | concordant |
| Éclairage : points par circuit | 8 maximum, 1,5 mm², 10 ou 16 A | 123elec, schema-electrique.net | concordant |
| Éclairage : circuits par logement | 2 minimum | Schneider (résumé) | une source |
| Prises : par circuit 1,5 mm² / 16 A | 8 maximum | Legrand (guide 2022) | une source, à reconfirmer pour 2024 |
| Prises : par circuit 2,5 mm² / 20 A | 12 maximum | Legrand (guide 2022) | une source, à reconfirmer pour 2024 |
| Différentiels 30 mA | nombre et type selon la surface du logement | non trouvé de façon fiable | à fournir |

## Changements probables avec la série 2024 (à revoir à l'achat)

- Structure en série NF C 15-100-x ; partie 10 pour le logement. Date d'application obligatoire :
  sources divergentes (publication 2024-08-23, ou dépôts à partir du 2025-09-01).
- Différentiel de type F pour les circuits à variateur monophasé (pompe à chaleur, piscine) :
  recommandé ou exigé selon les sources.
- Parafoudre, réseau de communication et recharge de véhicule : nouveautés citées par les
  fabricants, valeurs non relevées.
- Limites de prises par circuit et répartition des différentiels : à reconfirmer.

## Liens

- [Legrand, prises de courant](https://www.legrand.fr/actualites/les-prises-de-courant-norme-nfc-15-100)
- [Selectra, prises obligatoires](https://selectra.info/energie/actualites/marche/prises-obligatoires-norme-nf-c-15-100)
- [ENGIE, comprendre la norme](https://particuliers.engie.fr/electricite/conseils-electricite/installation-electrique/comprendre-norme-nfc-15-100-norme-C15-100.html)
- [izi by EDF, prises](https://izi-by-edf.fr/blog/electricite-norme-nfc-15100-pour-prise)
- [123elec, éclairage](https://www.123elec.com/norme_electrique_eclairage)
- [schema-electrique.net, circuits spécialisés](https://www.schema-electrique.net/circuits-electriques-specialises.html)
- [circuia, section et disjoncteur](https://www.circuia.com/norme-nf-c-15-100/section-cable-disjoncteur)
- [elenco, section et disjoncteur](https://www.elenco.fr/blogs/faq-connecteurs-electriques/amperage-maximal-autorise-circuit-nfc15100)
- [Hager, norme NF C 15-100](https://hager.com/fr/normes/nfc-15-100)
- [Schneider Electric, sous-main 2024](https://download.schneider-electric.com/doc/ZZ8078/ZZ8078_Sous-main_NFC15-100_FR_2024.pdf)
- [FFB, la nouvelle NF C 15-100](https://www.ffbatiment.fr/actualites-batiment/actualite-bam/installations-electriques-la-nouvelle-nf-c15-100)

Ces pages ont été lues par résumé de moteur de recherche ; les sites n'étaient pas accessibles
directement depuis l'environnement. Thomas confirme chaque valeur sur sa norme.
