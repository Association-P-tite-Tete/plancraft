<!-- Fichier généré par `plancraft-cli docs formats` depuis le registre de plancraft-io (crates/plancraft-io/src/registry.rs). Ne pas l'éditer à la main. -->

# Formats lus et écrits

Niveaux : **complet** (tout ce que le format porte et que le modèle connaît), **partiel** (voir les manques), **prévu** (pas encore livré, story citée).

| Format | Version | Sens | Niveau | Extension | Bibliothèque ou outil | Licence | Story |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Projet PlanCraft (`plancraft`) | conteneur 1, project.json 30 | lecture et écriture | complet | .plancraft | zip (archive ZIP) | MIT | S01.2 |
| Modèle du projet (JSON) (`project_json`) | 30 | lecture et écriture | complet | .json | serde_json | MIT OR Apache-2.0 | S01.1 |
| Image PNG d'une vue (`png_view`) | PNG 1.2 | écriture | partiel | .png | png | MIT OR Apache-2.0 | S02.4 |
| SVG des vues (`svg`) | SVG 1.1 | écriture | prévu | .svg | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.10 |
| PDF vectoriel des planches (`pdf`) | PDF 1.7, PDF/A-2b | écriture | partiel | .pdf | krilla | MIT OR Apache-2.0 | S11.3 |
| PDF ou image en calque de décalque (`pdf_underlay`) | PDF 1.7 (une page) ; PNG, JPEG, TIFF, WebP | lecture | partiel | .pdf .png .jpg .jpeg .tif .tiff .webp | hayro (PDF) ; image (images) | MIT OR Apache-2.0 | S12.1 |
| IFC (export) (`ifc4`) | IFC 4 ADD2 TC1, vue de référence | écriture | partiel | .ifc | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.2 |
| IFC (import) (`ifc4_import`) | IFC 4, IFC 4.3 | lecture | prévu | .ifc | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.3 |
| DXF (`dxf`) | ASCII, version à fixer par S12.4 | lecture et écriture | prévu | .dxf | dxf | MIT | S12.4 |
| DWG (par conversion DXF) (`dwg`) | selon l'outil de conversion | lecture et écriture | prévu | .dwg | outil externe appelé en processus séparé, jamais lié : dwg2dxf et dxf2dwg de LibreDWG ou convertisseur déjà installé | GPL-3.0 (outil externe, hors produit) | S12.4 |
| glTF (`gltf`) | glTF 2.0 | lecture et écriture | prévu | .gltf .glb | gltf (lecture) ; écrivain du projet | MIT OR Apache-2.0 | S12.5 |
| OBJ (`obj`) | Wavefront OBJ | lecture et écriture | prévu | .obj | tobj | MIT | S12.5 |
| Projet au format ouvert SH3D (`sh3d`) | format ouvert (archive ZIP et Home.xml) | lecture | prévu | .sh3d | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.6 |
| Nuage de points E57 (`e57`) | ASTM E2807 | lecture | prévu | .e57 | e57 | MIT | S12.7 |
| Annotations BCF (`bcf`) | BCF 3.0 | lecture et écriture | prévu | .bcf | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.11 |
| Exigences d'information IDS (`ids`) | IDS 1.0 | lecture | prévu | .ids | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.12 |
| USDZ (réalité augmentée) (`usdz`) | USDZ | écriture | prévu | .usdz | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.14 |

## Manques des formats partiels

- **Image PNG d'une vue** : vue 3D (S06.2) ; export dans un fichier et résolution d'impression (S12.10)
- **PDF vectoriel des planches** : calques PDF masquables par catégorie (REQ-07 de S11.3)
- **PDF ou image en calque de décalque** : PDF protégé par mot de passe ; calques facultatifs du PDF : affichés tels que le document les règle ; traits vectoriels : tracés seulement, sans le texte ni les images ; TIFF : stocké converti en PNG ; GIF et BMP refusés
- **IFC (export)** : classification par pays : aucun pack n'en fournit encore ; doublages exportés en objets génériques ; escaliers sans forme
