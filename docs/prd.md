# PRD — PlanCraft

Statut : brouillon v0.1 (2026-12-04). Sera complété par l'étude fonctionnelle (`docs/research/`).

## 1. Problème
Les petites entreprises de rénovation et les marchands de biens dessinent leurs projets dans des outils
grand public (beaux rendus, mais pas de plans techniques ni de réseaux) ou dans des logiciels
professionnels chers et complexes. Aucun ne se pilote par une IA de bout en bout.

## 2. Utilisateurs
- **Entreprise de rénovation** (gérant, chef de chantier) : relevé de l'existant, plans projetés,
  électricité, plomberie, cuisine, charpente, métrés pour le chiffrage, plans de chantier.
- **Marchand de biens** : surfaces (habitable, SDP), options d'aménagement, dossier acquéreur avec
  rendus 3D, plans A0/A3 imprimables.
- **Particulier / artisan** : mode simple, plan et visite 3D.
- **IA (agent)** : construit et modifie le projet par commandes, à partir de croquis, photos, scans,
  PDF ou demandes écrites, et dialogue avec l'utilisateur.

## 3. Objectifs
- Deux modes : **simple** (outils réduits, valeurs par défaut) et **avancé** (tous les paramètres).
- 100 % des fonctions accessibles en commandes (CLI + MCP), rejouables et annulables.
- Plans imprimables à l'échelle jusqu'au A0, à la française (cartouche, cotations, légendes).
- Interopérabilité : IFC 4 en lecture/écriture, DXF/DWG, PDF, SVG, glTF/OBJ, import de projets
  de logiciels grand public quand leur format est ouvert ou documenté.

## 4. Périmètre MVP
1. Projet, niveaux, terrain simple ; murs, cloisons, doublages ; portes, fenêtres ; dalles, plafonds,
   trémies, escaliers simples.
2. Pièces automatiques, surfaces (habitable, SDP, au sol), étiquettes.
3. Cotation automatique et manuelle ; vues plan, élévations, coupes, 3D.
4. Électricité (symboles, circuits, tableau, contrôles de base NF C 15-100).
5. Plomberie / eau (arrivées, évacuations, appareils).
6. Cuisine (meubles bas/hauts, plan de travail, électroménager, élévation cotée).
7. Mise en page : feuilles A4 à A0, cartouche, échelles, export PDF.
8. Existant / démoli / projeté (plans de rénovation).
9. Serveur MCP + CLI ; import d'un croquis/plan image comme calque à décalquer.
10. Export IFC, DXF, glTF ; rendu 3D temps réel et images.

## 5. Hors MVP (V1/V2)
Toiture et charpente complètes, métrés et chiffrage reliés à un ERP (Dolibarr), rendus photoréalistes,
visite 360°, collaboration temps réel, scan LiDAR → modèle, génération automatique depuis photo,
DPE/RE2020, dossier de permis.

## 6. Exigences non fonctionnelles
Hors ligne d'abord ; projets ouverts en < 2 s pour une maison ; format de projet ouvert et
documenté (JSON + ressources) ; multiplateforme (macOS, Windows, Linux, navigateur).

## 7. Mesure du succès
Un projet réel (maison R+1 avec cave, ~90 m²) dessiné, coté, électrifié, plomberie et cuisine
incluses, exporté en A0 PDF et en IFC, entièrement par l'IA à partir des plans existants.
