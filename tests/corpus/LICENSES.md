# Corpus d'interopérabilité : licences et sources

Corpus de la story S12.9 : au moins trois fichiers par format lu (REQ-01), chacun listé ici avec
sa licence, son auteur et sa source (REQ-02). Le test `cargo test -p plancraft-io --test corpus`
échoue si un fichier du corpus manque dans ce tableau, si sa licence n'est pas admise (MIT,
Apache-2.0, CC0-1.0, CC-BY-4.0), si son auteur ou sa source sont vides, ou si une ligne désigne un
fichier absent. Un fichier trouvé en ligne sans licence claire ne va pas dans le corpus.

Les dossiers portent l'identifiant du format dans le registre (`io.formats.list`) ; les projets
de référence (format `plancraft`) sont dans `reference/`. Le DWG n'a pas de dossier : il est lu
par conversion en DXF avec un outil externe GPL, absent de la CI, et le DXF converti relève du
corpus `dxf/`.

Production : `PLANCRAFT_UPDATE_CORPUS=1 cargo test -p plancraft-io --test corpus --test roundtrip`
réécrit les fichiers produits par PlanCraft et `expected.json` ;
`bash tests/corpus/tools/make_corpus.sh` télécharge les fichiers tiers (empreintes vérifiées) et
fait les conversions par des outils indépendants.

| Fichier | Licence | Auteur | Source |
| --- | --- | --- | --- |
| `reference/maison-plain-pied.plancraft` | MIT | Projet PlanCraft | produit par le projet : `crates/plancraft-io/tests/interop/reference.rs` |
| `reference/maison-r1-cave.plancraft` | MIT | Projet PlanCraft | produit par le projet : `crates/plancraft-io/tests/interop/reference.rs` |
| `reference/appartement.plancraft` | MIT | Projet PlanCraft | produit par le projet : `crates/plancraft-io/tests/interop/reference.rs` |
| `plancraft_block/salon.plancraft-block` | MIT | Projet PlanCraft | produit par le projet : `block.export`, test `corpus.rs` |
| `plancraft_block/coin-repas.plancraft-block` | MIT | Projet PlanCraft | produit par le projet : `block.export`, test `corpus.rs` |
| `plancraft_block/chambre.plancraft-block` | MIT | Projet PlanCraft | produit par le projet : `block.export`, test `corpus.rs` |
| `project_json/ancien-v1.json` | MIT | Projet PlanCraft | écrit à la main : version 1 du format, à migrer |
| `project_json/maison-plain-pied.json` | MIT | Projet PlanCraft | produit par le projet : `write_project`, test `corpus.rs` |
| `project_json/appartement.json` | MIT | Projet PlanCraft | produit par le projet : `write_project`, test `corpus.rs` |
| `pdf_underlay/plancraft-deux-pages.pdf` | MIT | Projet PlanCraft | produit par le projet : `underlay::minimal_pdf`, test `corpus.rs` |
| `pdf_underlay/libreoffice-plan.pdf` | MIT | Projet PlanCraft | `tools/plan-maison-plain-pied.svg` converti par LibreOffice 24.2 (`tools/make_corpus.sh`) |
| `pdf_underlay/imagemagick-plan.png` | MIT | Projet PlanCraft | `tools/plan-maison-plain-pied.svg` rendu par LibreOffice puis écrit par ImageMagick (`tools/make_corpus.sh`) |
| `pdf_underlay/imagemagick-plan.jpg` | MIT | Projet PlanCraft | idem, JPEG écrit par ImageMagick |
| `pdf_underlay/imagemagick-plan.tif` | MIT | Projet PlanCraft | idem, TIFF (LZW) écrit par ImageMagick |
| `pdf_underlay/imagemagick-plan.webp` | MIT | Projet PlanCraft | idem, WebP écrit par ImageMagick |
| `dxf/plancraft-maison-plain-pied-r2013.dxf` | MIT | Projet PlanCraft | produit par le projet : `export.dxf`, test `corpus.rs` |
| `dxf/ezdxf-ascii-r12.dxf` | MIT | Manfred Moitzi (ezdxf) | jeu d'essai d'ezdxf 1.4.5, `integration_tests/data/ASCII_R12.dxf`, https://pypi.org/project/ezdxf/1.4.5/ |
| `dxf/ezdxf-small-r14.dxf` | MIT | Manfred Moitzi (ezdxf) | jeu d'essai d'ezdxf 1.4.5, `integration_tests/data/small_r14.dxf`, https://pypi.org/project/ezdxf/1.4.5/ |
| `dxf/ezdxf-telemetre-disto-s910.dxf` | MIT | Manfred Moitzi (ezdxf) | jeu d'essai d'ezdxf 1.4.5, `integration_tests/data/Leica_Disto_S910.dxf` (relevé de télémètre), https://pypi.org/project/ezdxf/1.4.5/ |
| `dxf/ezdxf-dxflib.dxf` | MIT | Manfred Moitzi (ezdxf) | jeu d'essai d'ezdxf 1.4.5, `integration_tests/data/cc_dxflib.dxf`, https://pypi.org/project/ezdxf/1.4.5/ |
| `gltf/plancraft-maison-plain-pied.glb` | MIT | Projet PlanCraft | produit par le projet : `export.gltf`, test `corpus.rs` |
| `gltf/khronos-box.glb` | CC-BY-4.0 | © 2017 Cesium | glTF Sample Assets (Khronos), `Models/Box/glTF-Binary/Box.glb`, https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/Box |
| `gltf/khronos-box-vertex-colors.glb` | CC0-1.0 | Marco Hutter | glTF Sample Assets (Khronos), `Models/BoxVertexColors/glTF-Binary/BoxVertexColors.glb`, https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/BoxVertexColors |
| `gltf/Triangle.gltf` | CC0-1.0 | Marco Hutter | glTF Sample Assets (Khronos), `Models/Triangle/glTF/Triangle.gltf`, https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/Triangle |
| `gltf/Triangle.bin` | CC0-1.0 | Marco Hutter | glTF Sample Assets (Khronos), `Models/Triangle/glTF/Triangle.bin` (tampon de `Triangle.gltf`) |
| `gltf/khronos-triangle-embedded.gltf` | CC0-1.0 | Marco Hutter | glTF Sample Assets (Khronos), `Models/Triangle/glTF-Embedded/Triangle.gltf`, https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/Triangle |
| `gltf/SimpleMeshes.gltf` | CC0-1.0 | Marco Hutter | glTF Sample Assets (Khronos), `Models/SimpleMeshes/glTF/SimpleMeshes.gltf`, https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/SimpleMeshes |
| `gltf/SimpleMeshes.bin` | CC0-1.0 | Marco Hutter | glTF Sample Assets (Khronos), `Models/SimpleMeshes/glTF/SimpleMeshes.bin` (tampon de `SimpleMeshes.gltf`) |
| `obj/plancraft-maison-plain-pied.obj` | MIT | Projet PlanCraft | produit par le projet : `export.obj`, test `corpus.rs` |
| `obj/plancraft-maison-plain-pied.mtl` | MIT | Projet PlanCraft | produit par le projet : `export.obj` (matériaux de l'OBJ) |
| `obj/cube-quadrangles.obj` | MIT | Projet PlanCraft | écrit à la main : faces à quatre sommets, normales, coordonnées de texture |
| `obj/cube-quadrangles.mtl` | MIT | Projet PlanCraft | écrit à la main : matériau du cube |
| `obj/tabouret-indices-negatifs.obj` | MIT | Projet PlanCraft | écrit à la main : indices négatifs, plusieurs objets, sans MTL |
| `bcf/bcf-client-mur.bcf` | MIT | Projet PlanCraft | écrit par la bibliothèque libre tierce bcf-client 0.9.0 (`scripts/ci/check_bcf.py --make-fixture`) |
| `bcf/bcf-client-orthogonal.bcf` | MIT | Projet PlanCraft | écrit par bcf-client 0.9.0 (`scripts/ci/check_bcf.py --make-orthogonal`) |
| `bcf/plancraft-deux-remarques.bcf` | MIT | Projet PlanCraft | produit par le projet : `bcf.export`, test `crates/plancraft-commands/tests/bcf.rs` |
| `sh3d/maison-deux-niveaux.sh3d` | MIT | Projet PlanCraft | écrit par l'équipe : `tools/make_sh3d.py` |
| `sh3d/studio-sans-niveau.sh3d` | MIT | Projet PlanCraft | écrit par l'équipe : `tools/make_sh3d.py` |
| `sh3d/atelier-mur-courbe.sh3d` | MIT | Projet PlanCraft | écrit par l'équipe : `tools/make_sh3d.py` |
| `ifc/plancraft-maison-r1-cave.ifc` | MIT | Projet PlanCraft | produit par le projet : `export.ifc`, test `corpus.rs` |
| `ifc/buildingsmart-simple-scene-ifc4.ifc` | CC-BY-4.0 | buildingSMART International Ltd. | jeu de certification buildingSMART, `IFC 4.0.2.1 (IFC 4 ADD2 TC1)/Simple-Scene/Building-Architecture.ifc`, https://github.com/buildingSMART/Sample-Test-Files ; adapté : en-tête sans le nom du logiciel d'origine (`tools/make_corpus.sh`) |
| `ifc/buildingsmart-simple-scene-ifc4x3.ifc` | CC-BY-4.0 | buildingSMART International Ltd. | jeu de certification buildingSMART, `IFC 4.3.2.0 (IFC 4.3 ADD2)/Simple-Scene/Building-Architecture.ifc`, https://github.com/buildingSMART/Sample-Test-Files ; adapté : en-tête sans le nom du logiciel d'origine (`tools/make_corpus.sh`) |
| `ids/plancraft-murs-coupe-feu.ids` | MIT | Projet PlanCraft | écrit pour le projet (contrôle IDS, S12.12) |
| `ids/plancraft-maquette-livrable.ids` | MIT | Projet PlanCraft | écrit pour le projet (contrôle IDS, S12.12) |
| `ids/plancraft-restrictions.ids` | MIT | Projet PlanCraft | écrit pour le projet (contrôle IDS, S12.12) |

Outils de production (non lus comme corpus) : `tools/make_corpus.sh` et
`tools/plan-maison-plain-pied.svg` (plan exporté par `view.export`, MIT).

## Témoins du format de projet (S26.4)

Hors corpus d'échange (non contrôlés par `corpus.rs`) : un projet par version du format, pour
vérifier les migrations. Tous produits ou écrits par le projet PlanCraft.

- `format/vNN.plancraft` : CC0-1.0, produits par `plancraft-cli dev corpus-format --version NN`
  (binaire du dernier commit de chaque version) ;
- `format/vNN.expected.json` : CC0-1.0, projets migrés écrits par le test `format_versions.rs`
  (`PLANCRAFT_UPDATE_CORPUS=1`) ;
- `format/fields.json` : CC0-1.0, produit par `scripts/checks/format_corpus.py fields` ;
- `format/scripts/steps.json`, `format/scripts/files/temoin.dxf` (deux lignes DXF R12) et
  `format/scripts/files/temoin.glb` (un triangle glTF) : CC0-1.0, écrits à la main ;
- `format/tools/corpus_driver.rs` : MIT OR Apache-2.0, pilote du format v1 (CLI sans `run`).
- `format/scripts/files/http/` : réponses enregistrées du plan cadastral (Géoplateforme de l'IGN,
  mairie de Talant), copiées de `crates/plancraft-commands/tests/fixtures/cadastre/` pour le témoin
  v51 : © IGN, Licence Ouverte Etalab 2.0.
