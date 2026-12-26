---
title: Partir d'un plan existant
help_id: guide.import
order: 18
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
| `.plancraft` | ouvre ce projet à la place de l'autre |

Déposé sans projet ouvert, le fichier en crée un nouveau.

## Vérifier l'échelle

Un DXF porte ses dimensions. Une image ou un PDF se pose à une échelle provisoire : contrôlez toujours
une longueur connue avec l'outil **{{t:tool-dimension}}**.

Le réglage de l'échelle à la souris n'existe pas encore. Il se fait par la commande
`underlay.calibrate`, en ligne de commande ou par un [assistant IA](assistant.md) : deux points de
l'image et leur distance réelle.

## Redessiner par-dessus

Tracez les murs en cliquant sur ceux du modèle ([murs](murs.md)). Tapez les longueurs relevées sur
place plutôt que de vous fier au trait : un scan est souvent déformé. Une pièce fermée se colore et
cache le modèle dessous ; tracez donc d'abord les murs extérieurs, puis les cloisons d'après les
cotes.

Voir aussi : [votre premier plan](premierplan.md), [exporter](export.md).
