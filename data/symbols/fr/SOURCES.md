# Jeu de symboles français — sources

Symboles électriques de plan (`elec.json`, S08.1), dessinés par le projet à partir de
descriptions textuelles et d'une légende des usages, sans calque ni copie d'un fichier de dessin
existant (INV-4) : chaque symbole est retracé à la main en primitives vectorielles (lignes,
cercles, arcs, textes) d'après la forme générale et les lettres de la convention.

- Esprit des symboles : série de normes de symboles graphiques CEI/NF EN 60617, citée par
  référence seulement (base de données payante, non consultée pour le dessin).
- Légende des symboles d'implantation résidentielle selon les usages de la NF C 15-100, fournie
  par le responsable du projet le 2026-12-12 (document de travail de trois pages, cinq sections :
  commandes et interrupteurs ; points lumineux ; prises de courant et courant faible ; circuits
  spécialisés ; distribution, ventilation et sécurité). Elle fixe la liste des types et la forme
  générale de chaque symbole ; le document lui-même n'est pas versé au dépôt.
- Usages de plan décrits dans des sources pédagogiques publiques (fiches de cours
  d'électricité du bâtiment de l'enseignement professionnel) : prise représentée par un
  demi-cercle relié au mur, commande par un cercle avec un trait oblique, point lumineux par un
  cercle barré d'une croix, points spécialisés repérés par une abréviation.

Correspondance légende → type (`ElecKind`) :

| Légende | Type | Dessin |
| --- | --- | --- |
| Interrupteur simple allumage | `switch` | cercle, tige vers le mur, trait oblique à crochet |
| Interrupteur double allumage | `double_switch` | idem, deux crochets |
| Interrupteur va-et-vient | `two_way_switch` | trait oblique traversant, crochets aux deux bouts |
| Permutateur | `intermediate_switch` | deux traits croisés, crochets aux quatre bouts |
| Interrupteur à voyant lumineux | `pilot_light_switch` | simple allumage, croix dans le cercle |
| Bouton poussoir | `push_button` | cercle et point central |
| Interrupteur variateur | `dimmer` | simple allumage barré d'une flèche oblique |
| Commande de volet roulant | `shutter_control` | carré, flèches montée et descente |
| Point lumineux au plafond | `ceiling_light` | cercle barré d'une croix |
| Applique murale | `wall_light` | cercle barré d'une croix sur une barre au mur |
| Spot encastré / projecteur | `spotlight` | petit cercle barré, arc au-dessus |
| Réglette / tube lumineux | `batten_light` | rectangle allongé partagé en deux |
| Luminaire étanche | `waterproof_light` | cercle barré, repère « ET » |
| Prise de courant 16 A | `socket` | demi-cercle sur un trait, relié au mur |
| Bloc de prises multiples (×2, ×3…) | `socket` avec `quantity` | prise et repère « ×N » |
| Prise commandée | `switched_socket` | prise et trait à crochet |
| Prise étanche | `waterproof_socket` | prise, repère « ET » |
| Prise réseau RJ45 | `rj45` | prise, lettres « RJ » |
| Prise TV / antenne | `tv_socket` | triangle sur une tige |
| Prise chargeur USB | `usb_socket` | prise, lettres « USB » |
| Prise ou sortie de câble 32 A | `socket32a` (variante encadrée « PC » : `hob`) | prise, « 32A » |
| Circuit spécialisé four | `oven` | cadre « F » |
| Circuit spécialisé lave-linge | `washing_machine` | cadre « LL » |
| Circuit spécialisé lave-vaisselle | `dishwasher` | cadre « LV » |
| Circuit spécialisé sèche-linge | `dryer` | cadre « SL » |
| Alimentation chauffe-eau | `water_heater` | cadre « CE » |
| Sortie de câble chauffage | `heating_outlet` | cadre « CH » |
| Véhicule électrique | `ev_charger` | cadre « VE » |
| Tableau électrique général | `distribution_board` | rectangle barré en diagonale |
| Coffret de communication | `communication_box` | rectangle « COM » |
| Boîte de dérivation / connexion | `junction_box` | carré barré d'une croix |
| Bouche ou groupe VMC | `ventilation` | cercle « VMC » |
| Détecteur de fumée | `smoke_detector` | cercle « DAAF » |
| Prise de terre | `earth_electrode` | tige et trois traits décroissants |

Hors légende : `cable_outlet` (sortie de câble générique : tige terminée par une flèche ouverte et
barrée), gardé pour les sorties sans usage précisé.

Contrôle des symboles avant fusion : relecture par un électricien de l'association.
