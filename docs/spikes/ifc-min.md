# Spike S00.10 — IFC 4 minimal relu par IfcOpenShell en CI

Ticket #211 · Story `docs/stories/S00.10.md` · Code jetable : `spikes/ifc-min/` (hors workspace).

## Décision

**Écrivain IFC maison confirmé.** Un écrivain STEP d'environ 600 lignes de Rust (tests compris), sans aucune
dépendance, produit un IFC 4 que IfcOpenShell relit sans une erreur, règles EXPRESS comprises,
avec une géométrie exacte au millimètre. IfcOpenShell reste un outil de contrôle en CI, jamais
lié au produit.

## Ce qui a été construit

- `src/step.rs` : écriture ISO 10303-21 (instances `#n`, réels avec point décimal, énumérations,
  listes, valeurs typées, chaînes encodées `\X2\…\X0\` pour les accents : fichier ASCII pur).
- `src/lib.rs` : le modèle IFC 4, écrit d'après le schéma publié par buildingSMART : projet et
  unités (mm, m², m³, rad), contexte géométrique, site > bâtiment > niveau ; **mur**
  5 000 × 200 × 2 500 mm percé d'une **ouverture** garnie d'une **porte** 900 × 2 100 mm
  (`IfcRelVoidsElement`, `IfcRelFillsElement`), **dalle** 5 000 × 4 000 × 200 mm, **espace**
  4 800 × 3 800 × 2 500 mm. Géométrie : profils rectangulaires extrudés (`SweptSolid`).
  GlobalId déterministes (22 caractères de l'alphabet IFC) pour des fichiers reproductibles.
- `outils/relire.py` : relecture IfcOpenShell (validation, rattachements, géométrie).
- Job CI `.github/workflows/spike-ifc-min.yml`.

## Résultats par critère

| Critère | Résultat |
| --- | --- |
| REQ-01 contenu | `IfcWall`, `IfcSlab`, `IfcDoor`, `IfcSpace` présents une fois chacun et rattachés au niveau. Test Rust + relecture. |
| REQ-02 format | En-tête `FILE_DESCRIPTION` / `FILE_NAME` / `FILE_SCHEMA(('IFC4'))`, vue `ReferenceView_V1.2`, toutes les références résolues, ASCII pur. 93 instances, 4,6 Kio, écrit en 0,14 ms. |
| REQ-03 validation CI | `ifcopenshell.validate` (schéma + règles EXPRESS) : **0 erreur**. Le job échoue sur toute erreur. Un **contrôle négatif** vérifie que le validateur refuse deux fichiers volontairement faux (énumération inconnue, liste vide interdite). |
| REQ-04 isolement | Le spike n'a aucune dépendance (`cargo tree` vérifié en CI). IfcOpenShell 0.9.0 (LGPL-3.0) est installé par `pip` dans le job seulement. |
| REQ-05 géométrie | Boîtes englobantes relues par le moteur géométrique d'IfcOpenShell : mur 5 000 × 200 × 2 500, dalle 5 000 × 4 000 × 200, porte 900 × 50 × 2 100, espace 4 800 × 3 800 × 2 500 mm, **écart 0,000 mm**. Volume du mur relu 2,1220 m³ : la baie est bien soustraite. |
| REQ-06 décision | Ce document. |

Piège relevé : `ifcopenshell.validate` doit recevoir le **chemin** du fichier, pas le fichier
déjà ouvert, sinon les erreurs de lecture (énumération inconnue) passent inaperçues. Le contrôle
négatif de la CI protège contre ce piège.

## Estimation pour S12.2 (export IFC complet)

Estimation, sans mesure : **8 à 12 jours** de développement pour le mapping du modèle PlanCraft.

- Écrivain STEP et squelette spatial : fait ici, à reprendre tel quel (1 jour pour le durcir).
- Murs à couches et matériaux (`IfcMaterialLayerSetUsage`), murs non rectangulaires
  (profils arbitraires depuis la géométrie 2,5D) : 2 à 3 jours.
- Portes, fenêtres et leurs types (`IfcDoorType`, `IfcWindowType`), ouvertures : 1 à 2 jours.
- Dalles, toitures, escaliers en extrusions ou maillages (`IfcTriangulatedFaceSet` pour le
  reste) : 2 jours.
- Espaces, propriétés et quantités (`Pset_*`, `Qto_*`, surfaces Carrez en propriétés maison) :
  2 jours.
- Validation de chaque cas par IfcOpenShell en CI, sur le modèle du job de ce spike : inclus.

## Reproduire

```sh
cd spikes/ifc-min
cargo test && cargo run --release            # écrit sortie/spike-s00-10.ifc
python -m venv .venv && .venv/bin/pip install -r outils/requirements.txt
.venv/bin/python outils/relire.py sortie/spike-s00-10.ifc
```

## Sources publiques

- IFC 4 (ISO 16739-1), documentation buildingSMART : https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/
- ISO 10303-21 (format STEP), présentation publique : https://en.wikipedia.org/wiki/ISO_10303-21
- IfcOpenShell : https://ifcopenshell.org, https://github.com/IfcOpenShell/IfcOpenShell
