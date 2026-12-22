<!-- Fichier généré par `plancraft-cli docs formats` depuis le registre de plancraft-io (crates/plancraft-io/src/registry.rs). Ne pas l'éditer à la main. -->

# Formats lus et écrits

Niveaux : **complet** (tout ce que le format porte et que le modèle connaît), **partiel** (voir les manques), **prévu** (pas encore livré, story citée).

| Format | Version | Sens | Niveau | Extension | Bibliothèque ou outil | Licence | Story |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Projet PlanCraft (`plancraft`) | conteneur 1, project.json 65 | lecture et écriture | complet | .plancraft | zip (archive ZIP) | MIT | S01.2 |
| Bloc de la bibliothèque utilisateur (`plancraft_block`) | bloc 1 | lecture et écriture | complet | .plancraft-block | zip (archive ZIP) | MIT | S14.5 |
| Modèle du projet (JSON) (`project_json`) | 65 | lecture et écriture | complet | .json | serde_json | MIT OR Apache-2.0 | S01.1 |
| Image PNG d'une vue (`png_view`) | PNG 1.2 | écriture | complet | .png | png | MIT OR Apache-2.0 | S02.4 |
| Image réaliste (PNG) (`png_realistic`) | PNG 1.2 | écriture | complet | .png | png | MIT OR Apache-2.0 | S06.11 |
| SVG des vues (`svg`) | SVG 1.1 | écriture | complet | .svg | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.10 |
| PDF vectoriel des planches (`pdf`) | PDF 1.7, PDF/A-2b | écriture | complet | .pdf | krilla | MIT OR Apache-2.0 | S11.3 |
| PDF ou image en calque de décalque (`pdf_underlay`) | PDF 1.7 (une page) ; PNG, JPEG, TIFF, WebP | lecture | partiel | .pdf .png .jpg .jpeg .tif .tiff .webp | hayro (PDF) ; image (images) | MIT OR Apache-2.0 | S12.1 |
| IFC (export) (`ifc4`) | IFC 4 ADD2 TC1, vue de référence | écriture | partiel | .ifc | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.2 |
| BCF (remarques liées aux objets) (`bcf`) | 3.0 | lecture et écriture | partiel | .bcf | zip, quick-xml | MIT | S12.11 |
| IFC (import) (`ifc4_import`) | IFC 4 ADD2 TC1, IFC 4.3 ADD2 (STEP) | lecture | partiel | .ifc | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.3 |
| DXF (`dxf`) | R2013 (AC1027) | lecture et écriture | partiel | .dxf | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.4 |
| DWG (par conversion DXF) (`dwg`) | selon l'outil de conversion | lecture et écriture | partiel | .dwg | outil externe appelé en processus séparé, jamais lié : dwg2dxf et dxf2dwg de LibreDWG ou convertisseur déjà installé | GPL-3.0 (outil externe, hors produit) | S12.4 |
| glTF (`gltf`) | glTF 2.0 | lecture et écriture | partiel | .gltf .glb | gltf (lecture) ; écrivain du projet | MIT OR Apache-2.0 | S12.5 |
| OBJ (`obj`) | Wavefront OBJ et MTL | lecture et écriture | partiel | .obj .mtl | tobj (lecture) ; écrivain du projet | MIT | S12.5 |
| Maquette imprimable (STL, 3MF) (`print3d`) | STL binaire ; 3MF Core 1.3 | écriture | partiel | .stl .3mf | manifold3d (booléens) ; écrivains du projet | MIT OR Apache-2.0 | S12.17 |
| Projet au format ouvert SH3D (`sh3d`) | format ouvert (archive ZIP et Home.xml) | lecture | partiel | .sh3d | zip, quick-xml | MIT | S12.6 |
| Nuage de points E57 (`e57`) | ASTM E2807 | lecture | prévu | .e57 | e57 | MIT | S12.7 |
| Exigences d'information IDS (`ids`) | IDS 1.0 | lecture | complet | .ids | quick-xml, regex | MIT | S12.12 |
| USDZ (réalité augmentée) (`usdz`) | USDZ (USDA texte, UsdPreviewSurface) | écriture | partiel | .usdz | PlanCraft (code du projet) | MIT OR Apache-2.0 | S12.14 |

## Manques des formats partiels

- **PDF ou image en calque de décalque** : PDF protégé par mot de passe ; calques facultatifs du PDF : affichés tels que le document les règle ; traits vectoriels : tracés seulement, sans le texte ni les images ; TIFF : stocké converti en PNG ; GIF et BMP refusés
- **IFC (export)** : classification par pays : aucun pack n'en fournit encore ; doublages exportés en objets génériques ; escaliers sans forme
- **BCF (remarques liées aux objets)** : lignes, plans de coupe, images posées et couleurs des points de vue ignorés ; documents joints et extraits de modèle ignorés
- **IFC (import)** : IFCXML et IFCZIP ; IFC2X3 refusé ; murs courbes ou en L : objets maillés ; découpes booléennes : emprise de l'opérande principal ; profils paramétrés autres que rectangle et cercle (I, L, T, U…) : objet ignoré ; escaliers, toitures, réseaux : objets maillés
- **DXF** : import: TEXT, MTEXT, HATCH, 3D ; import: binaire
- **DWG (par conversion DXF)** : import: TEXT, MTEXT, HATCH, 3D
- **glTF** : export : binaire .glb seulement ; import : objets de bibliothèque (pas de scène), maillages triangulés ; import : ni animations, ni peaux, ni extensions KHR ; texture de couleur seule
- **OBJ** : import : objets de bibliothèque (pas de scène) ; unités en mètres et axe vertical +y supposés ; MTL : couleur, transparence, rugosité (Pr), métal (Pm), texture de couleur (map_Kd)
- **Maquette imprimable (STL, 3MF)** : murs, baies, niches, planchers et toitures seulement : ni escaliers, ni menuiseries, ni mobilier ; STL : tous les objets dans un seul fichier, sans noms ; application de bureau seulement (booléens natifs)
- **Projet au format ouvert SH3D** : modèles 3D et textures du fichier (licences inconnues) : meubles remplacés ; murs courbes ramenés à leur corde, murs en pente à leur plus grande hauteur ; lignes, cotes, textes, caméras, escaliers et toitures non repris ; fichiers sans Home.xml (anciennes versions) refusés
- **USDZ (réalité augmentée)** : export seulement ; scène de l'export glTF (pas de sol) ; couleur de base texturée seule (pas de carte de rugosité ni de normales)
