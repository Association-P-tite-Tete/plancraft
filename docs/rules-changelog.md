# Journal des changements de règles

Toute pull request qui modifie un fichier de règles (`data/rules/<pays>/*.json`) ajoute ici une
entrée, en tête de liste, qui cite l'identifiant de **chaque** règle ajoutée, modifiée ou retirée.
Le contrôle « Journal des règles » (`scripts/rules_watch.py changelog`, job *Règles story,
clean-room, MCP*) refuse la PR sinon (S18.8).

Format d'une entrée :

```
## AAAA-MM-JJ — story ou motif (#PR)
- `fr.domaine.regle` : ce qui change (valeur, version du texte, statut), source citée et datée.
```

Une revérification sans changement de valeur s'inscrit aussi : `verified_on` change, donc la règle
change. La tâche mensuelle « Veille réglementaire » (`.github/workflows/rules-watch.yml`) ouvre ou
met à jour le ticket « Veille réglementaire : règles à revérifier » quand une version en vigueur a
été vérifiée il y a plus de 12 mois.

Les entrées antérieures au 2026-12-19 ont été reconstituées depuis l'historique du dépôt.

## 2026-12-27 — relecteur nommé par l'association (#692)
Aucune valeur, date ni statut ne change : « Association P'tite Tête » remplace le nom d'une personne, comme dans les autres règles.
- `fr.surface.habitable`, `fr.surface.habitable_minimum`, `fr.surface.floor_area`, `fr.surface.carrez_tolerance` : `verified_by` et texte de la source.
- `fr.surface.carrez` : texte de la source seulement.

## 2026-12-27 — ventilation : source de l'article 3, limite de l'article 4
- `fr.ventilation.extract_rates` : aucune valeur ne change. Source : arrêté du 24 mars 1982, article 3, sur Légifrance, à la place de fiches de fabricants ; les 25 valeurs ont été comparées au texte officiel par l'association. `verified` le 2026-12-27 (Association P'tite Tête).
- `fr.ventilation.reduced_rates` : la dernière ligne vaut pour 7 pièces principales exactement (`*_min_7`, au lieu de `*_min_7_plus`), comme dans l'article 4 ; au-delà, aucune valeur. Les 21 valeurs ne changent pas. `verified` le 2026-12-27 (Association P'tite Tête).

## 2026-12-26 — contrôle de l'installation électrique (#350)
Aucune valeur, source ni statut ne change : ces règles disent maintenant comment elles se contrôlent.
- `fr.electrical.rooms`, `fr.electrical.dedicated`, `fr.electrical.circuits`, `fr.electrical.installation` : contrôlées par `elec.check`.
- `fr.electrical.rooms`, `fr.electrical.dedicated`, `fr.electrical.circuits`, `fr.electrical.installation` : texte de la source, « relevé interne » à la place d'un prénom, car il s'affiche dans le panneau Conformité ; valeurs et statuts inchangés.

## 2026-12-23 — contrôles de `rules.check` (#585)
Aucune valeur, source ni statut ne change : ces règles disent maintenant comment elles se contrôlent.
- `fr.stairs.new_dwelling` : contrôles de largeur, hauteur de marche et giron ; limitée au profil `new_sale` (l'accessibilité des maisons individuelles neuves ne vise pas celle que le propriétaire construit pour son propre usage : CCH, ancien art. R. 111-18-4, d'après les fiches publiques de la DREAL Occitanie et de la DDT du Haut-Rhin, lues le 2026-12-23). Les maisons construites pour être louées sont aussi visées, mais le profil `rental` couvre surtout l'ancien : elles ne sont pas contrôlées, et `rules.check` comme le panneau Conformité le disent (`profile_notes`).
- `fr.safety.guardrail_height` : contrôle des étages, en erreur comme dans `railing.check`.
- `fr.safety.window_guard` : contrôle des étages, en avertissement (la protection peut exister sans être dessinée).
- `fr.decence.main_room` : contrôlée par `decency.check`, limitée au profil `rental` (décret n° 2002-120 : logements loués).
- `fr.stairs.blondel`, `fr.stairs.riser_height`, `fr.stairs.headroom`, `zz.stairs.blondel`, `zz.stairs.riser_height`, `zz.stairs.headroom` : contrôlées par `stair.check`.
- `fr.construction.guardrail_gaps` : contrôlée par `railing.check`.
- `fr.plumbing.waste_slope` : contrôlée par `plumb.check`.

## 2026-12-23 — S05.4 décence, règle validée (#578)
- `fr.decence.main_room` : valeurs inchangées (9 m² et 2,20 m, ou 20 m³, seuils compris) ; passe de `unverified` à `verified` le 2026-12-23 (Association P'tite Tête) pour le critère dimensionnel national (décret n° 2002-120, art. 4 ; surface et volume habitables : CCH, art. R. 156-1). Résumé complété : règlement sanitaire départemental et colocation à baux individuels hors de la règle.

## 2026-12-23 — S05.4 décence, texte relu sans changement de valeur (#355)
- `fr.decence.main_room` : valeurs inchangées ; source précisée (décret n° 2002-120, art. 4, version consolidée en vigueur au 1er avril 2026, consultée le 2026-12-19) ; reste `unverified` jusqu'à sa relecture.

## 2026-12-22 — S05.6 surface Carrez, relecture sur le texte (#360)
- `fr.surface.carrez` : valeurs inchangées ; début de vigueur corrigé du 23 au 29 mai 1997 ; passe de `unverified` à `verified` le 2026-12-19 (décret n° 67-223, art. 4-1 et 4-2, lus dans les copies publiées par la CLCV et Juridoc, date d'après l'index de Légifrance, consultés le 2026-12-19).

## 2026-12-19 — S18.11 exigences thermiques de l'existant, relecture (#379)
- `fr.thermal.opaque_min_r`, `fr.thermal.glazing`, `fr.thermal.climate_zone` : ajoutées : versions 2007-2017 des parois opaques, Ug strict, protections solaires et Sw du non-résidentiel séparés, fenêtres de toit et coffres (arrêté du 3 mai 2007, art. 3 à 13, Légifrance, 2026-12-19) ; `fr.thermal.opaque_min_r` et `fr.thermal.glazing` `verified` le 2026-12-19 (Association P'tite Tête) ; `fr.thermal.climate_zone` reste `unverified` (correspondances à recouper).

## 2026-12-19 — S18.14 validité des diagnostics, relecture (#366)
- `fr.diagnostics.dpe`, `fr.diagnostics.lead`, `fr.diagnostics.termites`, `fr.diagnostics.gas`, `fr.diagnostics.electrical`, `fr.diagnostics.asbestos`, `fr.diagnostics.risks`, `fr.diagnostics.sanitation`, `fr.diagnostics.measurement` : ajoutées ; limites strictes en mois calendaires, exception plomb, certificat gaz visé, amiante sans validité illimitée, mesurages distincts (CCH, CSP, lois de 1965 et 1989, Légifrance, 2026-12-19) ; `verified` le 2026-12-19 (Association P'tite Tête).

## 2026-12-19 — S18.13 seuils RE2020 des extensions, relecture (#384)
- `fr.thermal_new.extension_regime`, `fr.thermal_new.application_dates` : bornes strictes, version 2022 refaite (R. 172-3 historique, arrêté du 4 août 2021 art. 3 II), grille des surélévations de juillet 2026, dates d'application précisées ; sources Légifrance consultées le 2026-12-19 ; `verified` le 2026-12-19 (Association P'tite Tête).

## 2026-12-19 — S18.6 garde-corps, escaliers et DTU, relecture (#382)
- `fr.construction.guardrail_gaps`, `fr.construction.dtu_editions`, `fr.plumbing.waste_slope`, `fr.plumbing.waste_diameter`, `fr.safety.guardrail_height`, `fr.safety.window_guard`, `fr.stairs.blondel`, `fr.stairs.riser_height`, `fr.stairs.headroom`, `fr.stairs.new_dwelling` : ajoutées ou modifiées. `verified` le 2026-12-19 (Association P'tite Tête) : `fr.safety.guardrail_height`, `fr.safety.window_guard` (CCH R. 134-59), `fr.stairs.new_dwelling` (arrêté du 24 décembre 2015, art. 12), `fr.stairs.blondel`, `fr.stairs.headroom` (calepin « Escalier en bois », 2018), `fr.construction.dtu_editions`. Restent `unverified` : `fr.stairs.riser_height` (repère à confirmer), `fr.construction.guardrail_gaps` (NF P01-012), `fr.plumbing.waste_slope` et `fr.plumbing.waste_diameter` (NF DTU 60.11 P2 : plafond de 3 % et minima par appareil retirés).

## 2026-12-19 — S18.12 tri des déchets de chantier (#368)
- `fr.waste.sorting_streams`, `fr.waste.sorting_exemptions`, `fr.waste.quote_content`, `fr.waste.deposit_slip`, `fr.waste.register`, `fr.waste.hazardous_tracking` : ajoutées (code de l'environnement, Légifrance, consulté le 2026-12-19) ; relues sans correction, `verified` le 2026-12-19 (Association P'tite Tête).

## 2026-12-19 — S18.5 NF C 15-100 du logement, relecture (#346)
- `fr.electrical.circuits`, `fr.electrical.rooms`, `fr.electrical.dedicated`, `fr.electrical.installation` : trois périodes (avant A5, A5 à partir du 2015-11-28, série 2024 à partir du 2025-09-01), séjour à l'arrondi supérieur de S/4 (minimum 5 jusqu'à 28 m², au moins 7 au-delà), socles comptés un par un dès A5, petite cuisine à 3 prises, différentiels par circuit, éclairage 2024 selon les pièces principales, recharge de véhicule si prévue (guides publics consultés le 2026-12-19, norme non lue) ; restent `unverified`.

## 2026-12-19 — S18.10 aération, gaz et détecteur de fumée (#374)
- `fr.safety.smoke_detector`, `fr.ventilation.principles`, `fr.ventilation.extract_rates`, `fr.ventilation.reduced_rates`, `fr.ventilation.reduced_h2_h3`, `fr.ventilation.gas_appliance_air` : ajoutées (arrêtés du 24 mars 1982 et du 23 février 2018, CCH R. 142-2, consultés le 2026-12-19) ; relues sans correction, `verified` le 2026-12-19 (Association P'tite Tête).

## 2026-12-19 — S18.7 TVA des travaux et DPE (#375)
- `fr.dpe.primary_energy_factor`, `fr.dpe.class_thresholds`, `fr.dpe.input_data`, `fr.tax.standard_rate`, `fr.tax.renovation_rate`, `fr.tax.energy_renovation_rate`, `fr.tax.client_statement` : ajoutées (CGI, arrêtés DPE, consultés le 2026-12-19) ; relues sans correction, `verified` le 2026-12-19 (Association P'tite Tête).

## 2026-12-19 — S23.3 pack des projets sans pays (#337)
- Pack `data/rules/zz/` (juridiction `ZZ`, alias `none`), recommandations d'ergonomie seulement
  (`nature: practice`, sévérité `advice`) : `zz.ergonomics.corridor_width`,
  `zz.ergonomics.door_clear_width`, `zz.ergonomics.door_height`, `zz.stairs.blondel`,
  `zz.stairs.riser_height`, `zz.stairs.headroom` : ajoutées, chacune avec une source publique ou
  `project_recommendation`.

## 2026-12-17 — S08.3 circuits et tableau électrique (#321)
- `fr.electrical.circuits` : ajoutée, deux versions (avant et depuis le 2025-09-01), `unverified`
  (relecture humaine à faire, norme non lue par l'IA).

## 2026-12-17 — S09.2 réseaux d'eau et d'évacuation (#320)
- `fr.plumbing.waste_slope`, `fr.plumbing.waste_diameter` : ajoutées, règles de l'art,
  `unverified`.

## 2026-12-12 — S23.1 packs de règles par juridiction (#291)
- Pack `data/rules/fr/` (manifeste `pack.json`) ; cas de test (`cases`) ajoutés à chaque règle :
  `fr.surface.habitable`, `fr.surface.habitable_minimum`, `fr.surface.carrez`,
  `fr.surface.carrez_tolerance`, `fr.surface.floor_area`, `fr.surface.footprint`,
  `fr.decence.main_room`, `fr.safety.guardrail_height`, `fr.stairs.blondel`,
  `fr.stairs.riser_height`, `fr.stairs.headroom`. Versions, valeurs et statuts inchangés.

## 2026-12-11 — S18.2 règles de surfaces et de décence sourcées (#275)
- `fr.surface.habitable`, `fr.surface.habitable_minimum`, `fr.surface.floor_area`,
  `fr.surface.carrez_tolerance` (version du 2014-12-22) : `verified` le 2026-12-11 par
  l'association P'tite Tête sur le texte officiel.
- `fr.surface.carrez`, `fr.surface.footprint`, `fr.decence.main_room` : sources consultées
  ajoutées (`consulted_on`, `consulted_via`), restent `unverified`.

## 2026-12-09 — S18.1 référentiel (#268), S04.2 trémies (#270), S04.3 escaliers (#271)
- Premières règles saisies, `unverified` : surfaces (`fr.surface.habitable`, `fr.surface.carrez`),
  garde-corps (`fr.safety.guardrail_height`), escaliers (`fr.stairs.blondel`,
  `fr.stairs.riser_height`, `fr.stairs.headroom`).
