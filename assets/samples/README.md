# Projets d'exemple

Dessinés par les commandes de PlanCraft, sous la licence du dépôt, sans ressource importée.

| Fichier | Contenu | Script |
| --- | --- | --- |
| `maison-plain-pied.plancraft` | Maison de plain-pied, une feuille A3 : premier contact et visite guidée | `scripts/samples/make_sample.json` |
| `maison-de-ville.plancraft` | Maison de ville à rénover, trois niveaux, tous les réseaux, trois planches A0 : cas complet pour développer | `scripts/samples/make_maison_de_ville.json` |

Régénérer après un changement de format ou de commande :
`PLANCRAFT_UPDATE_SAMPLE=1 cargo test -p plancraft-cli --test sample`.

## Maison de ville

Images calculées par un moteur externe depuis l'export GLB du projet, sans texture.

![Côté cour](../../docs/images/exemples/maison-de-ville-cour.jpg)
![Côté rue](../../docs/images/exemples/maison-de-ville-rue.jpg)
![Séjour](../../docs/images/exemples/maison-de-ville-sejour.jpg)
![Cuisine](../../docs/images/exemples/maison-de-ville-cuisine.jpg)
![Rez-de-chaussée vu de dessus](../../docs/images/exemples/maison-de-ville-plan-rdc.jpg)
![Étage vu de dessus](../../docs/images/exemples/maison-de-ville-plan-etage.jpg)
