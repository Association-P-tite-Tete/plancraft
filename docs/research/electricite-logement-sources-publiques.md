# Électricité du logement : valeurs tirées de sources publiques

Valeurs de départ pour les règles électriques du référentiel (S18.5), relevées le 2026-12-05 dans des
guides publics de fabricants, de fournisseurs d'énergie et de sites spécialisés. **Aucune valeur ne
vient du texte de la norme NF C 15-100**, qui est protégé et dont l'éditeur s'oppose au traitement par
IA. Toutes les règles qui en découlent sont saisies `unverified` ; Cédric les contrôle sur sa norme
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

## Série 2024 (NF C 15-100-10 et parties liées) : relevé du 2026-12-05

Valeurs de la série 2024 issues des guides techniques publics de fabricants et d'organismes
(Schneider Electric, Promotelec, Tereva, Circuia), rassemblées par Cédric. Les valeurs de
l'édition 2002 n'y sont pas reprises. Statut : `unverified`, avec la mention « relevé Cédric,
sources publiques », jusqu'à un contrôle sur le texte 2024 acheté.

| Règle | Valeur 2024 |
| --- | --- |
| Séjour | < 20 m² : 5 prises ; 20 à 24 m² : 6 ; 24 à 28 m² : 7 ; > 28 m² : 7 minimum ; + 2 prises près des prises de communication du séjour |
| Séjour ouvert sur cuisine | surface prise en compte = surface totale − 8 m² |
| Chambre | 3 prises |
| Cuisine > 4 m² | 6 prises dont 4 au-dessus du plan de travail ; + 1 prise à 1,80 m minimum pour la hotte ; aucune au-dessus de l'évier ni des feux |
| Cuisine ≤ 4 m² | 3 prises |
| Salle d'eau | 1 prise hors volumes ; 1 point lumineux |
| WC | aucune prise obligatoire ; 1 point lumineux |
| Entrée, circulation | 1 point lumineux ; prise seulement si logement soumis à l'accessibilité (0,90 à 1,30 m) |
| Autre pièce > 4 m² | 1 prise |
| Cellier, buanderie > 4 m² | 1 prise + 1 point lumineux ; garage attenant : 1 point lumineux |
| Extérieur | 1 point lumineux par entrée principale ou de service ; aucune prise obligatoire |
| Toutes pièces | 1 point lumineux minimum (socle DCL), commande près de chaque accès |
| Communication | séjour : 2 prises RJ45 ; T2 : + 1 dans une autre pièce ; T3 et plus : + 1 dans deux autres pièces |
| Hauteurs | prises ≤ 20 A : axe entre 0,05 et 1,30 m ; prises 32 A : 0,12 m minimum ; accessibilité : 0,90 à 1,30 m |
| Circuits spécialisés | 4 minimum : 1 cuisson 32 A / 6 mm² + 3 circuits 20 A / 2,5 mm² (lave-linge, lave-vaisselle, sèche-linge, four, congélateur) |
| Chauffe-eau | 2,5 mm², 20 A ; contacteur heures creuses |
| Recharge de véhicule | circuit dédié par point de charge, différentiel 30 mA dédié type A ou F |
| Éclairage | 8 points max par circuit, 1,5 mm², 16 A max ; 2 circuits minimum (1 pour un studio ou T1) |
| Prises par circuit | 8 max en 1,5 mm² / 16 A ; 12 max en 2,5 mm² / 20 A |
| Prises du plan de travail | circuit dédié 2,5 mm² / 20 A, 6 prises max (hors hotte) |
| Différentiels 30 mA | 2 minimum par logement ; 8 circuits max par différentiel ; type A (ou F) pour cuisson, lave-linge, sèche-linge, recharge de véhicule ; type F pour variateurs (PAC, climatisation, piscine) |
| Salle d'eau | liaison équipotentielle supplémentaire ; volumes 0, 1, 2 jusqu'à 2,25 m, volume 2 = 0,60 m autour du volume 1 |
| Tableau | réserve de 20 % en maison individuelle ; gaine technique logement obligatoire en neuf |
| Application | publiée le 2024-08-23, obligatoire à partir du 2025-09-01 (travaux neufs, extensions, rénovations complètes) |

### Règles ajoutées par le relevé v2 (série 2024)

| Règle | Valeur 2024 |
| --- | --- |
| Décompte des prises | 1 socle = 1 prise, pour le minimum par pièce comme pour le maximum par circuit (un bloc double compte 2) |
| Espace technique (ETEL) | zone de 600 × 250 mm minimum sur toute la hauteur ; organes de manœuvre du tableau et de l'appareil de coupure entre 0,90 et 1,80 m (1,30 m max en logement accessible) ; ni eau ni gaz dans l'ETEL |
| Prise de terre | résistance ≤ 100 Ω ; barrette de mesure accessible ; conducteur principal 16 mm² cuivre isolé ou 25 mm² cuivre nu |
| Production locale | aucun générateur (kit solaire) branché sur une prise ; circuit dédié au tableau |
| Détecteurs d'arc | recommandés sur les circuits terminaux ≤ 63 A des chambres et constructions combustibles |
| Communication | prises RJ45 à 1,30 m maximum, près d'une prise 16 A ; rapport de vérification remis au maître d'ouvrage |
| Escaliers, accessibilité | éclairage sans zone d'ombre dans les escaliers ; 20 lux au sol sur les cheminements des logements accessibles |
| Parafoudre | obligatoire en zone à forte densité de foudre avec alimentation aérienne, ou bâtiment avec paratonnerre ; protection de proximité au-delà de 10 m (au lieu de 30 m) ; parafoudre sur la ligne cuivre de communication si parafoudre BT |
| Chauffage électrique | puissance max par circuit : 1,5 mm² / 10 A → 2 250 W, 16 A → 3 500 W ; 2,5 mm² / 20 A → 4 500 W ; 4 mm² / 25 A → 5 750 W ; 6 mm² / 32 A → 7 250 W |
| Administratif | version de la norme indiquée sur l'attestation Consuel ; qualification IRVE au-delà de 3,7 kW |

## Édition 2002 (amendement A3, 2010) : écarts avec 2024

Valeurs fournies par Cédric pour l'édition 2002/A3, recoupées quand c'est possible avec des guides
publics. Elles servent aux projets dont la date de référence est antérieure au 2025-09-01 (S18.9).
Ne sont listées que les valeurs différentes de la série 2024. Statut : `unverified`.

| Règle | Valeur 2002/A3 | Recoupement public |
| --- | --- | --- |
| Séjour | 1 prise par tranche de 4 m², minimum 5, jusqu'à 40 m² ; minimum 10 au-delà de 40 m² | règle « par 4 m², minimum 5 » recoupée ; seuil 40 m² / 10 prises non recoupé (l'A5 de 2015 passe à « minimum 7 au-delà de 28 m² ») |
| Prises par circuit | 5 max en 1,5 mm² / 16 A ; 8 max en 2,5 mm² / 20 A | recoupé (guides pratiques sur la période 2002-2015) |
| Prises du plan de travail | 8 max sur le circuit dédié | non recoupé |
| Éclairage | 2 circuits minimum si le logement dépasse 35 m², sinon 1 | recoupé |
| Différentiels 30 mA | ≤ 35 m² : 2 ; 35 à 100 m² : 3 ; > 100 m² : 4 (relevé Cédric, v2) | principe recoupé ; nombres par palier divergents selon les sources |
| Décompte des prises | prise simple = 1 ; bloc double = 1 ; bloc triple ou quadruple = 2 | non recoupé (depuis l'A5 : 1 socle = 1 prise) |
| Recharge de véhicule, communication RJ45, type F | absents de l'édition 2002/A3 | recoupé |
| Application | en vigueur au 2010-02-13 ; remplacée par l'A5 (2015) puis par la série 2024 | recoupé |

Sources de recoupement : [Legrand, guide amendement 5](https://www.legrand.fr/sites/default/files/legrand-norme-nfc-15-100.pdf),
[ABB, amendement 5](https://library.e.abb.com/public/5ce5a4dd0ee94d5792a57151d9fd7fd2/NF%20C%2015-100%20amendement%205.pdf),
[Meleec, fiche A5](http://www.meleec.org/Pages/Amendement_A5.pdf),
[installation-renovation-electrique.com](https://www.installation-renovation-electrique.com/installation-electrique/raccordement-electrique/cabler-vos-prises-electriques-en-1-5mm2/).

Point de vigilance : entre l'A3 (2010) et la série 2024, l'amendement A5 (2015) a changé plusieurs
valeurs (prises par circuit, différentiels, séjour). Un projet de 2016 à 2025 relève de l'A5 : ses
valeurs sont proches de celles de 2024 et restent à saisir comme troisième version datée.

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
directement depuis l'environnement. Cédric confirme chaque valeur sur sa norme.

## Fiche des éditions et note d'accès (S18.5)

Saisie dans `data/rules/fr/electrical.json` le 2026-12-19 : règles `fr.electrical.rooms`
(équipement minimal par pièce, décompte des blocs de prises), `fr.electrical.dedicated` (circuits
spécialisés) et `fr.electrical.installation` (différentiels 30 mA, circuits d'éclairage), en plus
de `fr.electrical.circuits` (S08.3). Toutes `unverified`.

| Édition | Parties utiles au logement | Application | Version saisie |
| --- | --- | --- | --- |
| NF C 15-100 (2002) + amendement A3 (2010) | partie 7-771 (locaux d'habitation) | jusqu'au 2025-08-31 dans le référentiel | `1900-01-01` → `2025-09-01` |
| Amendement A5 (2015) | partie 7-771 | 2015 à 2025 | non saisi : un projet de cette période reçoit les valeurs de l'A3 |
| Série NF C 15-100-x (2024) | partie 10 (logement), parties générales liées | publiée le 2024-08-23, obligatoire à partir du 2025-09-01 | `2025-09-01` → |

Accès : la norme est payante et son éditeur s'oppose à tout traitement par IA. Aucune partie du
texte n'a été lue ni recopiée par l'IA ; les valeurs viennent des guides publics cités plus haut et
du relevé de Cédric. Chaque règle porte la source, la version, l'URL et la date de consultation
(`consulted_on`, `consulted_via`). Passage en `verified` : seulement après relecture de Cédric sur
son exemplaire, avec son nom et la date (REQ-09).

Lecture des paramètres de `fr.electrical.rooms` :
- séjour : prises exigées = surface ÷ `living_sockets_step_m2`, arrondie selon
  `living_sockets_rounding` (`ceil` : arrondi supérieur ; `floor_plus_one` : partie entière + 1,
  qui donne les paliers < 20 m² → 5, 20-24 → 6, 24-28 → 7), au moins `living_sockets_min`, au plus
  `living_sockets_max_required` s'il existe ; au-delà de `living_sockets_large_area_m2`, au moins
  `living_sockets_large_min` ; séjour ouvert sur cuisine : surface diminuée de
  `living_open_kitchen_deduct_m2` ;
- cuisine : au-delà de `kitchen_area_m2`, `kitchen_sockets_min` dont
  `kitchen_worktop_sockets_min` au-dessus du plan ; sinon `kitchen_small_sockets_min` ;
- bloc de prises : un bloc double compte `socket_double_counts`, triple `socket_triple_counts`,
  quadruple `socket_quad_counts`.
