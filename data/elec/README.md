# Catalogue électrique

`devices.json` : un enregistrement par type d'appareil électrique (S08.1), lu par
`plancraft-commands` (`elec::catalog`). Champs : `kind` (type, voir `ElecKind` dans
`plancraft-model`), `mounting` (`wall` : accroché à la face de mur la plus proche ; `ceiling` :
posé au plafond) et `height` (hauteur de pose par défaut en mm au-dessus du sol fini ; absente
pour un appareil au plafond, qui prend la hauteur du plafond de sa pièce à son point, pente d'un
plafond rampant comprise, moins sa suspension). L'ordre des types est celui de la légende
française des symboles (`data/symbols/fr/SOURCES.md`).

Ces hauteurs sont des valeurs usuelles, sans valeur réglementaire. Toute hauteur réglementaire
relève du référentiel de règles (`data/rules/`, S08.4). Les symboles de plan sont rangés par jeu
dans `data/symbols/<jeu>/elec.json`.
