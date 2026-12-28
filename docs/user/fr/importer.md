---
title: Partir d'un plan existant
help_id: guide.import
order: 20
---

Un scan, une photo de plan, un PDF ou un fichier de dessin se pose sous votre dessin et sert de
modèle à suivre.

![Plan importé sous le dessin](/guide/captures/fr/importer.png)

## Poser le plan

1. Ouvrez votre projet et affichez le bon niveau.
2. Faites glisser le fichier depuis votre ordinateur jusque dans la vue.

| Fichier | Résultat |
| --- | --- |
| PNG, JPG, TIF, WebP | image sous le plan (`underlay.import`) |
| PDF | sa première page sous le plan (`underlay.import`) |
| DXF | traits du dessin, aux dimensions du fichier (`import.dxf`) |
| glTF (`.glb`, `.gltf`), OBJ | objet 3D dans la bibliothèque du projet (`import.model`) |
| BCF (`.bcf`) | [remarques reçues](revue.md) (`bcf.import`) |
| `.plancraft` | ouvre ce projet à la place de l'autre |

Déposé sans projet ouvert, le fichier en crée un nouveau.

Une image peut compter jusqu'à 178 millions de pixels en couleur, ou 536 en niveaux de gris : un plan
A0 scanné en couleur à 300 points par pouce passe. Trop grande, elle est refusée avec sa taille et la
taille admise : réduisez-la, ou convertissez-la en niveaux de gris.

## Mettre à l'échelle

Un DXF porte ses dimensions. Une image ou un PDF se pose à une échelle provisoire : l'outil
**{{t:tool-underlay-scale}}** s'ouvre tout seul pour la régler.

1. Cliquez un bout d'une longueur que vous connaissez : une cote du plan, la façade…
2. Cliquez l'autre bout. Un clic de plus corrige ce second point.
3. Tapez la longueur réelle, par exemple `8,40 m`, puis Entrée.

Choisissez la plus grande longueur connue : l'erreur de clic compte moins. Pour recommencer, reprenez
l'outil dans **{{t:trade-dimensions}}** (`underlay.scale`), puis contrôlez une autre longueur avec
**{{t:tool-dimension}}**.

## Redessiner par-dessus

Tracez les murs en cliquant sur ceux du modèle ([murs](murs.md)). Tapez les longueurs relevées sur
place plutôt que de vous fier au trait : un scan est souvent déformé. Une pièce fermée se colore et
cache le modèle dessous ; tracez donc d'abord les murs extérieurs, puis les cloisons d'après les
cotes.

## Ajouter un objet 3D

Un meuble trouvé en glTF ou en OBJ se dépose de la même façon. Une fiche demande son nom, sa
catégorie, sa licence et son auteur, écrits sur la page où vous l'avez trouvé. Après
**{{t:model-import-apply}}**, l'objet suit le pointeur : cliquez pour le poser. Il reste dans la
bibliothèque du projet. Seules les licences CC0, CC BY et CC BY-SA sont acceptées.

Voir aussi : [votre premier plan](premierplan.md), [exporter](export.md).
