# Étude fonctionnelle clean-room — logiciels de conception de maisons type Chief Architect

Date : 4 décembre 2026. Périmètre : sources publiques uniquement (site éditeur, base de connaissances, notes de version, forum public, presse spécialisée). Aucune décompilation, aucun installeur téléchargé, aucun texte ni visuel repris : tout est reformulé. Les numéros entre crochets renvoient à la section 8.

Conventions :
- Éditions : **S** = Home Designer Suite, **A** = Architectural, **P** = Pro (trois titres vendus jusqu'à la génération 2025) ; **HD** = Home Designer unifié (2026 et après) ; **CA** = Chief Architect Premier. « Toutes » = S, A, P, HD, CA.
- Priorités pour notre logiciel : **MVP** (indispensable au premier usage réel par une entreprise de rénovation ou un marchand de biens), **V1** (première version complète), **V2** (plus tard), **HP** (hors périmètre ou à ne pas reprendre).
- Niveau de preuve : sauf mention « à vérifier », chaque affirmation vient d'une page citée. Les attributions d'édition pour **HD** (unifié) sont partiellement déduites : l'éditeur ne publie plus de matrice détaillée, seulement un comparatif HD / Premier [5].

---

## 1. Synthèse

1. L'éditeur a simplifié sa gamme : il ne reste que **deux produits**, Home Designer (grand public, 495 $/an) et Chief Architect Premier (pro, 1 995 $/an), tous deux **en abonnement uniquement** [2][3][4]. Interiors a disparu en janvier 2023 [8], Suite / Architectural / Pro ont fusionné en 2026 [6].
2. Le cœur du produit est un **modeleur d'objets bâtiment paramétriques** (mur, pièce, ouverture, toit, escalier, meuble) : on dessine en plan, la 3D, les coupes, les métrés et les nomenclatures se déduisent.
3. La logique « simple / avancé » repose sur trois leviers : automatique contre manuel, valeurs par défaut contre réglage par objet, plafonds de quantité (niveaux, pages de mise en page) [7].
4. **Fait majeur** : depuis le 20 octobre 2026, Premier X18 embarque un **serveur MCP local expérimental** [10][11]. Notre idée n'est donc plus inédite, mais leur implémentation pilote surtout l'interface (clics, boîtes de dialogue) et refuse plusieurs opérations [12].
5. Points forts à reprendre : pièces intelligentes, toits et fondations automatiques, cuisines paramétriques, mise en page à l'échelle, liste de matériaux chiffrée, relevé LiDAR sur iPhone.
6. Points faibles exploitables : **pas d'IFC**, pas de collaboration temps réel, pas de phasage natif existant / démoli / projeté, métier américain (ossature bois, pieds-pouces, codes US), scripting en lecture surtout.
7. Rien n'est prévu pour la France : surfaces réglementaires, NF C 15-100, PMR, pièces de permis, DPE.
8. Recommandation : un modèle de données ouvert (compatible IFC), une API de commandes sémantiques exposée en MCP, et un seul logiciel avec deux profils d'interface.

---

## 2. Gamme et éditions

### 2.1 Gamme actuelle (décembre 2026)

| Produit | Cible | Prix public | Contenu | Source |
|---|---|---|---|---|
| Home Designer 2027 | Particuliers, bricoleurs | 495 $/an ou 79 $/mois | Toutes les fonctions Home Designer, mises à jour, catalogues gratuits, support | [2][3] |
| Chief Architect Premier X18 | Professionnels (concepteurs, constructeurs, rénovateurs, cuisinistes) | 1 995 $/an ou 229 $/mois ; 995 $ la première année pour un détenteur d'ancienne licence | Toutes les fonctions, catalogues premium, support prioritaire, import des relevés As-Built | [4][9] |
| Essai gratuit | Découverte | 0 | Presque tout, **sans enregistrement, impression, export ni visite virtuelle** ; sans date d'expiration | [3][4] |
| Visionneuse de fichiers | Clients, sous-traitants | 0 | Consultation seule des fichiers de projet | [1] |
| Application 3D Viewer (iOS, Android, web) | Clients | 0 (99 modèles sur le compte cloud, plus sur devis) | Visite du modèle, réalité augmentée sur table, coupe dynamique 6 plans | [19] |
| Application As-Built (iPhone / iPad) | Relevé sur site | 0 | Relevé LiDAR ou dessin, export vers le cloud puis import dans Premier | [18] |

Licence mono-utilisateur, installable sur plusieurs postes, un seul actif à la fois ; Mac et Windows ; garantie de remboursement de deux semaines sur l'annuel [3][4].

### 2.2 Gamme historique (utile pour comprendre le découpage simple / avancé)

Prix publics de la dernière génération vendue en licence définitive [7] : Suite 129 $, Architectural 249 $, Pro 595 $ (location Pro 59 $/mois). Une édition d'entrée « Essentials » et une déclinaison « Interiors » côté Home Designer ont existé puis disparu (prix non retrouvés ; à vérifier) [22]. Côté professionnel, Chief Architect Interiors (Premier sans ossature, terrasses, terrain) a été arrêté en janvier 2023, ses fonctions étant toutes dans Premier [8].

| Capacité | Suite | Architectural | Pro | Premier |
|---|---|---|---|---|
| Dessin 2D/3D, outils automatiques (toit, escalier, fondation, ossature, estimation) | oui | oui | oui | oui |
| Nombre de niveaux | 3 | 5 + combles + sous-sol | idem | illimité (hors combles et fondation) |
| Types de murs personnalisés (couches) | non | oui | oui | oui |
| Coupes | non | oui | oui + coupes tronquées | + coupes brisées, auto-détail |
| Cotes sur élévations | non | oui | oui | oui |
| Rendus stylisés et rendu physique | non | oui | oui | + lancer de rayons GPU complet, réglages matière |
| DWG/DXF | export seul | import + export | import + export | + import groupé, import en bloc |
| Toits, plafonds, ossature manuels | non | non | oui | + plafonds courbes, détails par mur |
| Mise en page imprimable | non | non | oui (5 pages) | illimitée, cartouches multiples, révisions |
| Cotes entièrement modifiables, angulaires | non | non | oui | + styles cuisine, cotes de niveaux |
| Calques | limité | limité | complet | + jeux de calques par vue, vues enregistrées |
| Prix unitaires (liste maîtresse), export tableur | non | non | oui | + nomenclatures par type d'objet, formules |
| Plan de travail et crédence sur mesure | non | oui | oui | oui |
| Meubles avancés (façades multiples, sans cadre, objets insérés) | non | non | oui | + catalogues de marques |
| Solides 3D, éditeur de matériaux, palettes de style | non | non | non | oui |
| Import du relevé mobile, affichage de référence 3D d'un autre fichier | non | non | non | oui |
| Scripting et macros | non | non | non | oui |
| Interface MCP pour agents IA | non | non | non | oui (expérimental) |

Sources : [1][5][7].

### 2.3 Home Designer unifié contre Premier (2026-2027)

D'après le comparatif officiel [5], HD possède : calques simples, valeurs par défaut, rendus (dont lancer de rayons temps réel depuis 2026 [6]), visites, liste de matériaux chiffrée, mise en page 5 pages, toits et ossature automatiques et manuels, cotes auto et manuelles, outils de dessin 2D, catalogue gratuit. Premier ajoute : jeux de calques et vues de plan enregistrées, nomenclatures, mise en page illimitée, plafonds courbes et à caisson, détails d'ossature, styles de cotes spécialisés, import du relevé mobile, affichage de référence 2D + 3D d'un fichier externe, 500 détails 2D modifiables, catalogues de fabricants, solides 3D, création de matériaux, palettes de style, texte et cotes en 3D, formation individuelle.

### 2.4 Logique « simple / avancé » : ce qu'il faut en retenir

| Levier observé | Comment il est utilisé | Transposition recommandée chez nous |
|---|---|---|
| Automatique contre manuel | Toit, plafond, ossature : génération en un clic partout ; édition manuelle plan par plan réservée au haut de gamme | Mode simple = génération automatique + quelques paramètres ; mode avancé = édition de chaque élément |
| Défauts contre réglage par objet | Les éditions basses héritent des défauts ; les hautes ouvrent chaque paramètre et permettent plusieurs jeux de défauts | Mode simple = styles prédéfinis (« cloison 72/48 », « doublage 100+13 ») ; mode avancé = composition couche par couche |
| Plafonds de quantité | Niveaux, pages de mise en page, formats d'export | **Ne pas reprendre** (logique commerciale, sans intérêt en open source) |
| Compatibilité ascendante | Un fichier pro s'ouvre dans l'édition grand public avec édition restreinte (couleurs, matériaux, mobilier) [7] | Un seul format, un seul moteur ; le mode ne change que l'interface, jamais les données |
| Documentation de chantier | Mise en page, nomenclatures, détails = marqueur « pro » | Mode simple = export PDF « plan + surfaces » en un clic ; mode avancé = planches composées |
| Assistance | Vérification du plan, assistants, aide contextuelle présents à tous les niveaux | À garder dans les deux modes ; en mode simple l'IA joue le rôle de l'assistant |

Principe proposé : **un seul binaire, deux profils d'interface** (simple / avancé) commutables à tout moment, avec divulgation progressive. Le profil filtre les outils et les panneaux de propriétés, pas le modèle.

---

## 3. Inventaire fonctionnel

### 3.1 Projet, niveaux, terrain

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Modèles de projet | Démarrage depuis un gabarit ; un projet existant peut devenir gabarit [1] | Toutes | MVP |
| Unités métriques ou impériales | Choisies à la création via le gabarit ; conversion d'un fichier existant délicate [20] | Toutes | MVP (métrique natif, mm) |
| Gestion de projet | Mode qui regroupe plan, mises en page et fichiers liés, export en archive unique, dossiers, étiquettes, notes, épinglage [1][13][17] | HD, CA | V1 |
| Navigateur de projet | Arborescence niveaux, vues, caméras, nomenclatures, détails, mises en page [1][6] | HD, CA | MVP |
| Niveaux | Ajout, insertion, échange de niveaux ; hauteurs par défaut ; combles et fondation gérés à part [1][7] | Toutes (3 à illimité) | MVP |
| Affichage de référence | Calque fantôme du niveau voisin ; en Premier aussi un autre fichier, en 2D et 3D [1][5] | Toutes / CA | MVP (niveau voisin), V1 (autre fichier) |
| Esquisse par bulles | Boîtes de pièces à disposer puis conversion en murs [1][7] | Toutes | V1 (idéal pour l'IA) |
| Vérification du plan | Contrôle automatique d'issues, de toiture et de murs avec liste de remarques [1] | Toutes | V1 (règles françaises) |
| Miroir et rotation du plan | Retournement ou rotation de l'ensemble [1][7] | S/A miroir, P/CA les deux | V1 |
| Informations client et concepteur | Fiche réutilisée par les champs automatiques des cartouches [1] | CA | MVP |
| Suivi du temps | Chronométrage par projet, client, tâche [1] | CA | HP (Dolibarr le fait) |
| Sauvegarde automatique, archives, historique d'actions | Archives planifiées, annulation multiple listée [1] | Toutes | MVP |
| Terrain | Périmètre, points, lignes et régions d'altitude, courbes de niveau, modificateurs (butte, creux), murs de soutènement [1][7] | Toutes (complet en P/CA) | V2 |
| Import topographique | Relevé géomètre (texte, DWG), traces GPS [1][9] | Toutes | V2 |
| Plan de masse | Limites par cap et distance, retraits, empreinte auto du bâtiment [1] | P, CA | V1 (plan de masse simple pour DP/PC) |
| Voirie et extérieurs | Routes, allées, trottoirs, bordures avec calcul de volumes [1] | Toutes | V2 |
| Terrasses bois | Génération de platelage, solives, poutres, garde-corps [1][7] | Toutes (avancé A+) | V2 |
| Végétaux, arrosage | Bibliothèque de plantes, croissance simulée, arrosage [1] | Toutes / CA | HP |
| Nord et ensoleillement | Flèche nord, position géographique, date et heure, études d'ombres [1][13] | P, CA | V1 |

### 3.2 Murs, cloisons, doublages

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Tracé de mur | Tracé en plan ou en 3D, accrochage, connexion auto des murs proches, dessin continu [1][9] | Toutes | MVP |
| Types de mur multicouches | Définition couche par couche (matériau, épaisseur, couche porteuse), bibliothèque de types [1] | A, P, HD, CA | MVP |
| Murs intérieurs / extérieurs / fondation | Types distincts avec comportements par défaut | Toutes | MVP |
| Mur bas + mur haut | Deux types superposés à hauteur réglable (soubassement, demi-cloison) [1] | A partiel, P, CA | V1 |
| Murs rampants ou à redans | Forme éditable en élévation [1] | P, CA | V1 |
| Niches | Réservation avec profondeur et habillage [1] | CA | V2 |
| Cloisons de séparation | Parois qui s'accrochent aux surfaces voisines [1] | CA | V1 |
| Régions de matériau sur mur | Zone avec revêtement ou composition différente (crédence, soubassement) [1] | CA | V1 |
| Revêtements muraux | Couches de finition par pièce [7] | A, P, CA | V1 |
| Murs doubles | Deux murs accolés gérés comme un ensemble (mitoyen) [1] | CA | V1 (mitoyenneté, doublage) |
| Contrôle des raccords | Choix manuel de la couche qui file aux jonctions [1] | CA | V2 |
| Hachures | Hachurage par type ou par segment (repérage du démoli, du renforcé) [1] | P, CA | MVP |
| Copie de propriétés | Outil qui aligne un mur sur un autre [1] | Toutes | V1 |
| Garde-corps et clôtures | Variantes de mur : poteaux, barreaux, panneaux, espacement ou nombre imposé [1][9] | Toutes (avancé P/CA) | V1 |
| Valeurs R | Résistance thermique saisie par paroi [1] | CA | V1 (R et U, base DPE) |
| Moulures et bardage 3D | Profils appliqués le long des murs, bardage volumique [1][9] | CA | V2 |
| **Doublage isolant sur mur existant** | Pas d'outil dédié repéré : passe par un type de mur ou un mur double | — | **MVP (à créer)** |

### 3.3 Portes, fenêtres, ouvertures

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Pose dans un mur | Clic sur le mur ; l'objet perce, se centre ou se cote, garde sa position relative | Toutes | MVP |
| Portes paramétriques | Battante, coulissante, à galandage, pliante, de grange, de garage ; défauts par type [1][7] | Toutes | MVP |
| Fenêtres paramétriques | Types courants, formes cintrées et en trapèze, petits-bois, vitrages [1][7] | Toutes | MVP |
| Sens et état d'ouverture | Symbole en plan et en élévation ; affichage ouvert en 2D et 3D [6][13] | Toutes / P+ | MVP |
| Baies en saillie | Bow-windows et oriels éditables, décomposables [1] | Toutes | V2 |
| Fenêtres d'angle | Jonction de deux châssis à l'angle [1][7] | P, CA | V2 |
| Ensembles composés | Plusieurs menuiseries soudées en un objet, enregistrables [1][9] | CA | V1 |
| Passages et ouvertures libres | Baie sans menuiserie | Toutes | MVP |
| Habillages | Encadrements, appuis, linteaux, tablettes [1][7] | Toutes / P+ | V1 |
| Occultations | Volets, stores, rideaux [1][7] | A, P, CA | V1 (volets roulants, battants) |
| Données thermiques | Surface vitrée et coefficient U par menuiserie [1] | CA | V1 |
| Ossature d'ouverture | Linteau et réservation brute paramétrables [1][7] | P, CA | V2 |
| Fenêtres de toit | Percent et chevêtrent le rampant [1] | Toutes (limité S/A) | V1 |

### 3.4 Sols, plafonds, escaliers, trémies

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Planchers par pièce | Complexe de plancher et finition par pièce, hauteurs indépendantes [1] | Toutes | MVP |
| Régions de sol | Zone de revêtement sans limite de pièce, calepinage (grille, chevrons) [1] | CA | V1 |
| Estrades | Plateformes surélevées auto-charpentées [1] | CA | V2 |
| Plafonds | Plats auto ; rampants, plans de plafond manuels, caissons avec moulures et LED [1][7] | Toutes / P / CA | MVP (plat, rampant), V1 (faux plafond, coffrage) |
| Soffites, retombées | Volumes d'habillage (signalés comme non détectés par le relevé mobile) [18] | Toutes | V1 |
| Escaliers | Droits, en L, en U en un clic entre niveaux ; balancés, courbes, marches évasées en haut de gamme [1][7] | Toutes (avancé P/CA) | MVP (droit, quart tournant, deux quarts), V1 (balancé) |
| Paliers et rampes | Paliers reliant des volées ; rampes avec pente, longueur ou hauteurs verrouillables [1][13] | Toutes | V1 |
| Trémie automatique | Ouverture du plancher supérieur déduite de l'escalier [1] | Toutes | MVP |
| Trous de dalle et de plancher | Réservations avec chevêtre [1] | P, CA | V1 |
| Mains courantes | Retours et prolongements conformes aux règles US [1] | P, CA | V1 (règles FR) |

### 3.5 Toitures et charpente

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Toit automatique | Généré depuis les murs extérieurs ; chaque mur porte une directive (pignon, croupe, pente) ; reconstruction auto [1][7] | Toutes | V1 |
| Plans de toit manuels | Dessin et édition plan par plan, jonctions [1][7] | P, HD, CA | V1 |
| Lucarnes | Lucarne en un clic, décorative ou structurelle [1][7] | Toutes / P+ | V2 |
| Complexes de toiture | Couches multiples (panneaux isolants) [1] | CA | V1 |
| Gouttières, rives, faîtages | Profils qui suivent le toit [1] | CA | V2 |
| Fondations | Dalle, vide sanitaire, sous-sol, plots, semelles auto, reconstruction selon le rez-de-chaussée [1] | Toutes (avancé P/CA) | V2 |
| Ossature automatique | Solives, montants, chevrons, linteaux en un clic ; par pièce ou par mur [1] | P, HD, CA | V2 |
| Ossature manuelle | Pièces posées à la main, conservées lors des reconstructions [1][9] | P, HD, CA | V2 |
| Fermes | Fermettes générées, détails cotés, pièces dans les métrés [1] | P, HD, CA | V2 |
| Poteaux-poutres, pièces multiples | Sections rondes ou carrées, éléments moisés [1][9] | P, CA | V2 |
| Listes de débit et d'achat | Bois classés par longueur avec prix [1][7] | Toutes | V2 |
| Export pour préfabrication de murs | Format d'un outil tiers de panneaux [1] | CA | HP |

Remarque marché : toute cette partie est pensée pour l'ossature bois nord-américaine. En rénovation française (maçonnerie, charpente traditionnelle ou fermettes existantes), la priorité est de **représenter** la charpente existante, pas de la calculer.

### 3.6 Pièces, surfaces, étiquettes

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Détection des pièces | Un contour fermé de murs devient une pièce ; séparateurs invisibles possibles | Toutes | MVP |
| Types de pièces | Le type pilote hauteur, finitions, moulures, comportements (prises auto, inclusion dans la surface) ; types personnalisables [1] | Toutes | MVP |
| Étiquette de pièce | Nom, dimensions, surface ; affichage par pièce ; visible aussi en 3D et en coupe depuis X18 [9] | Toutes | MVP |
| Surface « de vie » | Total calculé avec pièces incluses ou exclues une à une [1][7] | Toutes | MVP (remplacer par SHAB, Carrez, SDP, emprise) |
| Polylignes de pièce | Contours convertis en polylignes pour métrés et moulures [1] | CA | V1 |
| Chauffé / non chauffé | Attribut par pièce pour les calculs d'isolation [1] | CA | V1 |
| Édition multiple | Changement de type, plafond, plancher sur plusieurs pièces [1] | Toutes | V1 |
| Palettes de style | Jeu de finitions appliqué à une pièce en un geste [1][9] | CA | V1 (variantes pour acquéreur) |
| Nomenclature des pièces | Tableau des pièces avec surfaces [9] | CA | MVP |

### 3.7 Cotation et annotations

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Cotes manuelles | Linéaires, en chaîne, cumulées, d'axe, angulaires, point à point [1][7] | Toutes (complet P/CA) | MVP |
| Cotation extérieure auto | Chaînes extérieures en un clic, rafraîchies [1][7] | Toutes | MVP |
| Cotation intérieure auto | Chaînes par pièce | Toutes | V1 |
| Cotes temporaires et pilotantes | Sélection d'un objet → cotes provisoires ; saisir une valeur déplace l'objet [1][7] | Toutes | MVP |
| Cotes en 3D et en élévation | Cotes sur vues de coupe et caméras [1] | A+ / CA | V1 |
| Cotes de niveaux | Altitudes automatiques sur coupes et élévations [1][9] | CA | V1 |
| Formats | Unités, précision, double unité, texte personnalisé [1][21] | Toutes / P+ | MVP |
| Jeux de défauts de cotation | Plusieurs styles selon l'usage (plan, cuisine, ossature) [1] | CA | V1 |
| Saisie par télémètre laser | Mesure Bluetooth injectée dans la cote [1] | CA | V1 |
| Files porteuses | Axes repérés à numérotation auto [1] | CA | V2 |
| Texte, texte riche, flèches | Styles par calque, hyperliens, recherche-remplacement, correcteur [1] | Toutes | MVP |
| Repères et renvois | Bulles liées qui ouvrent la vue correspondante ; numérotation depuis la mise en page [1] | P, CA | V1 |
| Champs automatiques | Variables insérées dans textes et étiquettes (surface, n° de page, client) [1] | CA | MVP |
| Nuages de révision, table des révisions | Marquage des modifications et tableau associé [1] | CA | V2 |
| Notes numérotées | Notes reportées dans un tableau [1] | CA | V1 |
| Étiquettes d'objets | Étiquette auto par objet, masquable par vue [1][13] | P, CA | V1 |

### 3.8 Électricité

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Objets | Prises, interrupteurs, luminaires, courants faibles (TV, téléphone, sonnette, thermostat) depuis la bibliothèque [1][14] | Toutes | MVP |
| Pose | Clic sur mur, plafond, sol ou meuble ; hauteurs par défaut par type ; l'objet peut s'encastrer dans son support [13][14] | Toutes | MVP |
| Placement automatique des prises | Prises réparties à intervalle selon le type de pièce, prises protégées en cuisine et salle d'eau (règles US) [1][7] | Toutes | V1 (règles NF C 15-100) |
| Boîtiers multipostes | Regroupement de plusieurs appareils voisins en un bloc [13][14] | HD, CA | V1 |
| Liaisons | Trait courbe tiré entre appareils pour figurer la commande ; va-et-vient mis à jour automatiquement [1][14] | Toutes | MVP |
| Jeux de lumières | Groupes de luminaires par pièce ou par circuit pour le rendu [9] | CA | V2 |
| Nomenclature électrique | Tableau des appareils avec repères [1] | CA | MVP |
| Cotation des appareils | Les cotes savent repérer les objets électriques [13] | CA | V1 |
| **Tableau, circuits, protections, bilan de puissance** | **Non trouvé** : la liaison est graphique, sans calcul ni schéma unifilaire | — | **V1 (différenciant)** |

### 3.9 Plomberie et eau

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Appareils sanitaires | Lavabos, WC, baignoires, douches, éviers en bibliothèque, insérables dans les meubles [1] | Toutes | MVP |
| Plan de plomberie | Type de plan et jeu de calques dédiés ; tracé par outils de dessin (lignes 2D, polylignes 3D à profil) [1][5] | CA surtout | V1 |
| Nomenclature plomberie | Tableau des appareils [1] | CA | V1 |
| **Réseaux (alimentation, évacuation, pentes, diamètres)** | **Non trouvé** en tant qu'objets intelligents | — | V2 (évacuations avec pente, nourrices) |

### 3.10 CVC

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Équipements | Symboles de bibliothèque (bouches, unités) et nomenclature [1] | CA | V1 (VMC, PAC, radiateurs) |
| Export réglementaire énergie US | Fichier pour un outil de conformité américain [1] | CA | HP (remplacer par données DPE) |
| Réseaux de gaines, calculs de charge | Non trouvé | — | V2 |

### 3.11 Cuisine et salle de bain

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Meubles paramétriques | Bas, hauts, colonnes, angles, courbes ; dimensions, façades, tiroirs, plinthe, quincaillerie [1] | Toutes (avancé P/CA) | V1 |
| Composition de façade | Empilement libre de portes, tiroirs, niches, appareils ; répartition égalisée [7] | P, CA | V1 |
| Avec ou sans cadre | Recouvrements et jeux par bord [1][13] | P, CA | V2 |
| Plan de travail auto | Généré au-dessus des meubles bas alignés, y compris au-dessus d'un appareil encastré [6][13] | Toutes | V1 |
| Plan de travail sur mesure | Polyligne avec découpes, chants, épaisseur, retombée jusqu'au sol [1] | A, P, CA | V1 |
| Crédence | Polyligne qui contourne ouvertures et appareils [1] | A, P, CA | V1 |
| Fileurs et panneaux | Fileurs auto ou manuels, joues, panneaux d'extrémité [1][2] | P, CA | V1 |
| Moulures | Corniches, cache-lumière empilables [1] | Toutes | V2 |
| Objets insérés | Évier, plaque, four dans ou sur le meuble [1] | P, CA | V1 |
| Blocs | Cuisine entière enregistrée comme bloc réutilisable [1] | A, P, CA | V1 |
| Élévations de cuisine | Élévation par mur avec cotation selon l'association professionnelle US [1] | CA | V1 |
| Nomenclature meubles et quincaillerie | Tableaux dédiés avec vignette [1][9] | CA | V1 |
| Catalogues de marques | Portes, finitions, accessoires de fabricants [1][5] | CA | V2 (catalogues ouverts) |

### 3.12 Bibliothèques d'objets

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Navigateur de bibliothèque | Arborescence, recherche plein texte avec opérateurs, filtres, favoris, étiquettes [1] | Toutes | MVP |
| Volumétrie | Environ 6 500 à 8 800 objets génériques et plus de 45 000 objets de marques [7] | Toutes | — |
| Catalogues en ligne | Téléchargement et mise à jour à la demande [1] | Toutes | V1 |
| Bibliothèque utilisateur | Enregistrement d'objets, blocs, textes, motifs, tableaux, repères [1] | Toutes / CA | MVP |
| Import 3D en lot | Conversion d'un dossier de modèles en objets [1] | CA | V1 |
| Symboles intelligents | Objets qui s'accrochent au mur, au plafond, au meuble [1] | Toutes | MVP |
| Remplacement et peinture | Remplacer un objet par un autre partout, appliquer par « pinceau » selon une portée [1] | Toutes | V1 |
| Conversion en symbole | Sélection transformée en objet de bibliothèque [1] | CA | V1 |

Clean-room : aucune bibliothèque de l'éditeur ne peut être reprise. Sources ouvertes à privilégier : objets IFC libres, modèles sous licence CC0, catalogues fabricants publiés en IFC.

### 3.13 Matériaux et rendus 3D

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Matériaux | Texture, motif de hachure, propriétés physiques (rugosité, métal, émissif, transparence) [1] | Toutes | MVP |
| Pipette et pinceau | Prélever puis appliquer selon une portée (objet, pièce, niveau, projet) [1][7] | Toutes | MVP |
| Création de matériau | Générateur paramétrique et éditeur interactif en 3D [13] | CA | V2 |
| Matériaux par lot | Dossier de textures converti en matériaux [1] | CA | V1 |
| Rendu standard temps réel | Vue ombrée interactive | Toutes | MVP |
| Rendu physique | Lancer de rayons GPU, débruitage, profondeur de champ ; l'ancien mode CPU est retiré [1][13] | A+, HD, CA | V1 |
| Rendus stylisés | Aquarelle, trait, illustration technique, maquette blanche, vectoriel, maison de verre [1] | A+, CA | V1 (maquette blanche, trait) |
| Éclairage | Soleil selon lieu et date, ciel, sources avec intensité et température de couleur, variateur [1][9] | Toutes / P+ | V1 |
| Arrière-plans | Photo du site, image sphérique, image HDR éclairante [1] | Toutes / P+ | V1 |
| Panorama 360° | Export d'une image sphérique jusqu'à 8192 × 4096, partageable [1] | Toutes | V1 |
| Visite animée | Trajet par images clés, pause, soleil par clé, export vidéo, tour extérieur auto [1][13] | Toutes | V2 |
| Étude d'ensoleillement | Animation des ombres horodatée [1] | CA | V2 |
| Réalité virtuelle et augmentée | Casques VR sur poste ; RA sur l'application mobile [1][19] | Toutes | V2 |
| Export image | Haute définition, fond transparent, formats courants dont WebP [1][9] | Toutes / P+ | MVP |

### 3.14 Vues

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Plan | Vue principale d'édition, onglets multiples, écrans multiples [1][7] | Toutes | MVP |
| Perspective et axonométrie | Caméras nommées et enregistrées, vues isométriques prédéfinies [1] | Toutes | MVP |
| Vue d'ensemble et maison de poupée | Niveau courant sans plafond, ou bâtiment entier | Toutes | MVP |
| Élévations extérieures et intérieures | Caméras orthogonales ; génération auto des élévations de chaque mur d'une pièce [1] | Toutes / CA | MVP |
| Coupes | Coupe, coupe tronquée en profondeur, coupe brisée [1] | A+ / P+ / CA | MVP |
| Coupe dynamique | Curseur avec six plans de coupe, mis à jour en naviguant [1][6] | Toutes | V1 |
| Auto-détail | Hachures et isolant ajoutés automatiquement sur la coupe [1] | CA | V2 |
| Masquage des murs gênants | Les murs face à la caméra s'effacent dans les petites pièces [1][13] | Toutes | V1 |
| Vues de plan enregistrées | Vue = jeu de calques + défauts + échelle (plan élec, plan de démolition…) [1][5] | CA | MVP (clé pour les plans de rénovation) |
| Calques et jeux de calques | Calques par nature d'objet, jeux commutables, verrouillage, pipette de calque [1] | limité S/A, complet P/CA | MVP |

### 3.15 Mise en page, cartouches, impression

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Fichier de mise en page | Planches séparées du modèle, vues liées et mises à jour [1] | P, HD (5 p.), CA (illimité) | MVP |
| Envoi d'une vue à l'échelle | Chaque vue posée a son échelle, son cadre rognable, son étiquette automatique [1] | P, HD, CA | MVP |
| Gabarits de page | Pages modèles (cadre, cartouche) superposables à plusieurs pages [1] | CA | MVP |
| Champs de page | Numéro, titre, date, client, indice [1] | CA | MVP |
| Sommaire des planches | Tableau généré [1] | CA | V1 |
| Formats de papier | Tout format d'imprimante ou de traceur ; mise à l'échelle [1][7] | Toutes | MVP (A4 à A0 ISO) |
| Aperçu avant impression | Bords de papier, épaisseurs de trait [1] | Toutes | V1 |
| PDF | Impression vers PDF [1] | Toutes | MVP |
| Filigrane | Marque personnalisée sur plans et vidéos [1] | P, CA | V1 |
| Vues 3D en image | Résolution choisie à l'envoi sur la planche [6][13] | HD, CA | V1 |

### 3.16 Métrés, listes de matériaux, chiffrage

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Liste de matériaux | Générée depuis le modèle entier, une pièce ou une zone ; quantités par catégorie [1][7] | Toutes | MVP |
| Prix et marges | Prix unitaires, majoration, total [1] | Toutes (détail P/CA) | MVP |
| Liste maîtresse de prix | Prix mémorisés d'un projet à l'autre [1][7] | P, CA | MVP (branchée sur Dolibarr) |
| Composants par objet | Sous-éléments, codes, fournisseur, commentaires [1][7] | P, CA | V1 |
| Formules | Quantités calculées par script [1] | CA | V1 |
| Filtrage par calque | Un jeu de calques définit ce qui est compté [1] | CA | V1 (existant / neuf) |
| Polylignes de métré | Surface dessinée comptée et totalisée, utile en rénovation [9] | CA | MVP |
| Retrouver dans le plan | Ligne de liste → objet sélectionné [1] | Toutes | V1 |
| Nomenclatures | Portes, fenêtres, meubles, appareils, pièces ; colonnes libres, tri, vignettes, numérotation [1][9][13] | CA | MVP |
| Export | Tableur, CSV, texte, HTML, XML ; format d'un outil de gestion de chantier US [1] | P, CA | MVP (CSV, XLSX, API Dolibarr) |
| Instantanés de liste | Versions figées comparables [7] | P, CA | V1 |

### 3.17 Import / export

| Format ou flux | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| DWG / DXF 2D | Import (unitaire, groupé, en bloc) et export ; correspondance des calques [1][13] | S export, A+ complet | MVP (DXF), V1 (DWG via bibliothèque tierce) |
| Conversion dessin 2D → murs | Les lignes importées deviennent murs, portes, fenêtres [1] | CA | V1 |
| PDF | Import comme fond dans plan, planche ou détail ; export par impression [1] | Toutes | MVP |
| Images | Import BMP, JPG, PNG, GIF, TIFF, WebP ; mise à l'échelle d'un plan scanné [1][9] | Toutes | MVP |
| 3D entrant | DWG/DXF 3D, OBJ, 3DS, SKP, STL, DAE [1][7] | Toutes (STL A+) | V1 (OBJ, glTF, SKP si possible) |
| 3D sortant | DWG/DXF, 3DS, STL, DAE [1] | A+ | V1 (glTF, OBJ) |
| **IFC** | **Absent** des listes publiques [1] | — | **MVP (IFC4 lecture/écriture : notre avantage)** |
| glTF / USD | Absents [1] | — | V1 |
| Relevé mobile | Import depuis le cloud éditeur ; choix des calques ; photos annotées [17][18] | CA | V1 (RoomPlan, nuage de points) |
| Topographie | Texte, DWG, GPX [1] | Toutes | V2 |
| Réglages | Export et import de calques, défauts, types de murs, raccourcis, scripts [1] | CA | V1 |
| Archive de projet | Fichier unique embarquant les dépendances [1][13] | HD, CA | MVP |
| Formats retirés | VRML supprimé en X17 [13] | — | — |

### 3.18 Plans de rénovation (existant / démoli / projeté)

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Distinction par calques | Calques séparés pour murs neufs, existants, à démolir [1] ; **pas d'attribut de phase natif repéré** | CA | — |
| Masque de l'existant | Méthode documentée : figer l'existant en bloc 2D sur un calque verrouillé sous le plan [15] | CA | — |
| Deux fichiers superposés | Fichier « existant » affiché en référence sous le fichier « projet », en 2D et 3D [1][5] | CA | — |
| Hachures de démolition | Par type ou segment de mur [1] | P, CA | — |
| Débats d'utilisateurs | Le sujet revient régulièrement sur le forum, signe d'un manque [16] | — | — |
| **Notre cible** | Attribut de **phase** sur chaque objet (existant, à démolir, neuf, provisoire), filtres de vue (état des lieux, démolition, projet, superposé), métrés séparés démolition / neuf, volume de gravats | — | **MVP** |

### 3.19 Collaboration

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Édition simultanée | **Aucune** décrite [1] | — | V2 |
| Partage en lecture | Visionneuse gratuite, application 3D, liens et intégration web pour panoramas et visites [1][19] | Toutes | V1 (lien web de visualisation) |
| Aller-retour client | Le client modifie couleurs et matériaux dans l'édition grand public [1][7] | Toutes | V1 (variantes de finitions) |
| Notes pour le client | Notes exportées vers l'application mobile [1] | CA | V2 |
| Historique et révisions | Table des révisions sur planches ; pas de gestion de versions du modèle [1] | CA | V1 (format texte versionnable avec Git) |

### 3.20 Automatisation existante

| Fonction | Comportement observé | Éditions | Priorité |
|---|---|---|---|
| Champs et macros de texte | Variables intégrées et définies par l'utilisateur dans textes, étiquettes, tableaux [1] | CA | MVP |
| Scripting | Console Ruby ; lecture des attributs d'objets et calculs pour étiquettes et métrés ; documentation jugée mince par les utilisateurs ; création ou modification d'objets non documentée [1][23] | CA | — (chez nous : API complète) |
| Raccourcis et barres d'outils | Entièrement personnalisables, séquences de touches [1] | A+ / CA | V1 |
| Serveur MCP local | Voir ci-dessous | CA X18 | — |

**Le serveur MCP de Premier X18** (option expérimentale, build 28.2.1.14 du 20 octobre 2026) [10][11][17] :
- Activation dans les préférences puis redémarrage ; serveur local en Python, transport stdio, pas de service cloud. Nécessite un client local (ligne de commande, application de bureau, IDE) ; les clients web sont exclus. Gestion de projet et sauvegarde auto recommandées.
- Un second serveur facultatif traite les images et demande une clé d'API tierce.
- D'après un dépôt communautaire qui l'a observé de l'extérieur [12] : une trentaine d'outils relayés vers l'application ouverte. Lecture des objets, propriétés, pièces, sélection, vues, commandes, aide. Action par clics, sélection par identifiant, lecture et écriture des champs des boîtes de propriétés (seule voie d'édition fiable), export PDF / image / DWG.
- Limites rapportées [12] : interface non documentée et non versionnée ; suppression, lancement de commande, raccourcis, ouverture de document refusés ; contenu des textes illisible ; glisser-déposer simulé sans effet ; identifiants périmés après modification ; délais de garde courts.
- Retours du forum [11] : tracé de plans depuis une image à l'échelle correct après mise au point de procédures ; contrôle d'un plan contre un code du bâtiment réussi ; cuisines, salles de bain et placement de portes ratés sans guidage.

Enseignement : leur approche **pilote l'interface graphique**. Une API de commandes métier (« créer un mur de A à B », « poser une porte de 83 à 40 cm de l'angle ») sera plus fiable, testable et rapide.

---

## 4. Ce qui manque pour le marché français

| Sujet | Besoin français | État chez Chief Architect | Ce qu'il faut construire | Priorité |
|---|---|---|---|---|
| Unités | Mètres, cm, mm ; m² ; virgule décimale ; échelles 1/50, 1/100, 1/200 | Gabarit métrique disponible, conversion après coup fragile [20] | Métrique natif, mm en interne | MVP |
| Surface habitable | Art. R156-1 CCH : planchers clos, hauteur ≥ 1,80 m, hors murs, cloisons, marches, cages, gaines, embrasures ; exclusions (combles non aménagés, caves, garages, balcons…) | Une seule « surface de vie » paramétrable | Moteur de règles de surface avec justification pièce par pièce | MVP |
| Loi Carrez | Lots de copropriété, hauteur ≥ 1,80 m, lots < 8 m² exclus | Absent | Calcul par lot + attestation | MVP (marchand de biens) |
| Surface de plancher, emprise au sol | Art. R111-22 code de l'urbanisme : nu intérieur des façades, déductions (trémies, h < 1,80 m, stationnement…) | Absent | Calcul + tableau des surfaces pour formulaires | V1 |
| Surface utile, pondérée, tantièmes | Division en lots, états descriptifs | Absent | Notion de **lot** regroupant des pièces | V1 (marchand de biens) |
| NF C 15-100 | Nombre minimal de prises et points lumineux par pièce, circuits spécialisés, nombre de points par circuit, volumes de salle d'eau, gaine technique logement, différentiels 30 mA, communication | Placement auto selon règles US ; pas de tableau | Vérificateur de règles, répartition en circuits, schéma unifilaire, nomenclature du tableau | V1 |
| DTU | Mise en œuvre : cloisons en plaques (25.41), maçonnerie (20.1), menuiseries (36.5), carrelage (52.x), plomberie (60.x), ventilation (68.3), couverture (40.x) | Détails US | Bibliothèque de systèmes constructifs français + rappels de règles (entraxes, hauteurs limites) | V1-V2 |
| Accessibilité PMR | Largeurs de passage, aire de giration Ø 1,50 m, pentes de rampe, hauteurs de commande, salle d'eau adaptable | Rampe conforme à la norme US | Contrôles géométriques + gabarits de giration à poser | V1 |
| Escaliers et garde-corps | Relation de Blondel (2h + g), échappée, garde-corps de 1 m (NF P01-012) | Règles US | Vérifications à la française | V1 |
| RE2020 / DPE | Neuf : RE2020 ; existant : DPE (méthode 3CL), audit énergétique | Export vers un outil US, valeurs R et U | Export des métrés thermiques (parois, orientations, menuiseries, volumes) vers les logiciels DPE | V2 |
| Ventilation | VMC simple ou double flux, entrées d'air, débits | Absent | Objets + contrôle de présence par pièce humide | V2 |
| Cartouche français | Maître d'ouvrage, adresse, phase (ESQ, APS, APD, PC, DCE, EXE), échelle, indice, date, n° de plan | Cartouche libre | Gabarits A4-A0 prêts à l'emploi | MVP |
| Permis de construire / déclaration préalable | Pièces PCMI 1 à 8 ou DP 1 à 8 : situation, masse, coupe, notice, façades et toitures, insertion, photos proche et lointaine ; seuils 20 / 40 / 150 m² | Absent | Assistant de dossier générant les planches + aide au choix DP / PC | V1 |
| Dossier acquéreur | Plans avant / après, surfaces par lot, descriptif, visuels, visite 360° | Partiel (rendus, 360°) | Export « dossier de vente » en un clic | V1 |
| Chiffrage rénovation | Lots de travaux, TVA 20 / 10 / 5,5 %, démolition, gravats, main-d'œuvre | Matériaux surtout | Ouvrages composés (fourniture + pose), lien Dolibarr | MVP-V1 |
| Existant ancien | Murs épais irréguliers, faux aplombs, pans de bois, planchers bois | Murs d'épaisseur régulière | Murs à épaisseur variable, tolérance aux angles non droits | V1 |
| Vocabulaire et langue | Interface en français, termes de chantier | Anglais uniquement (à vérifier) | Français natif | MVP |

Les références réglementaires ci-dessus sont rappelées de mémoire : elles doivent être contrôlées sur Légifrance et auprès de l'AFNOR avant d'être codées en règles.

---

## 5. Panorama des concurrents

Prix indicatifs relevés fin 2026 dans la presse spécialisée [24][25][26] ; à confirmer sur les sites éditeurs.

| Logiciel | Positionnement | Prix indicatif | Points forts à reprendre | API / scripting / IA |
|---|---|---|---|---|
| Archicad (Graphisoft) | BIM architecte, très présent en France | Environ 2 400 à 2 850 $/an [24][25] | Filtre de rénovation natif (existant / démoli / neuf), IFC solide, mise en page intégrée | API C++, Python/JSON ; assistant IA ; MCP en bêta annoncé [27] ; serveur MCP communautaire [28] |
| Revit (Autodesk) | BIM généraliste, grands projets | Environ 3 000 $/an ; LT 560 $/an [25] | Phases natives, familles paramétriques, nomenclatures | API .NET, Dynamo ; serveur MCP officiel en préversion (lecture, écriture limitée) [28] |
| Vectorworks Architect | CAO/BIM hybride, bon en 2D | Environ 1 530 $/an [25] | Liberté de dessin, feuilles de calcul liées au modèle | Python, Marionette (nodal) |
| SketchUp Pro + LayOut | Modeleur libre + mise en page | Environ 399 $/an [25][26] | Simplicité du pousser-tirer, LayOut, immense bibliothèque en ligne | API Ruby complète |
| Live Home 3D | Aménagement grand public, Mac / iOS / Windows | Quelques dizaines d'euros (à vérifier) | Prise en main immédiate, 2D/3D côte à côte, relevé LiDAR | Pas d'API publique connue |
| Sweet Home 3D | Aménagement, libre (GPL) | Gratuit | Léger, import de plan scanné, bibliothèques libres | Greffons Java |
| Cedreo | Plans + rendus en ligne pour constructeurs | 79 à 119 $/mois en annuel [26] | Rendu en 5 minutes, présentation commerciale | Pas d'API publique ; pas d'export éditable [26] |
| Planner 5D | Aménagement grand public en ligne | Abonnement bas (à vérifier) | Reconnaissance de plan par IA, mobile | Pas d'API ouverte connue |
| Bonsai + IfcOpenShell | BIM natif IFC dans Blender, libre (Bonsai GPL, IfcOpenShell LGPL) | Gratuit | IFC comme format natif, plans, métrés, planning | API Python très complète ; serveur MCP communautaire [28] |
| FreeCAD (atelier BIM) | CAO paramétrique libre (LGPL) | Gratuit | Paramétrique, IFC, TechDraw | Python complet |
| That Open Engine / web-ifc | Briques web BIM (MIT / MPL) | Gratuit | Visualisation IFC dans le navigateur, composants prêts | TypeScript |

À noter : Live Home 3D, outil grand public répandu chez les marchands de biens, est la référence d'ergonomie pour notre mode simple.

Conséquences de licence pour un projet MIT ou Apache-2.0 : IfcOpenShell (LGPL) et web-ifc (MPL-2.0) sont utilisables comme dépendances sans contaminer notre code ; That Open (MIT) est directement compatible ; **le code de Bonsai, de Sweet Home 3D (GPL) ne peut pas être intégré**, seulement étudié ou piloté comme outil externe. Les licences sont à revérifier dans chaque dépôt.

Idées à reprendre en priorité : phases de rénovation (Archicad, Revit), IFC natif (Bonsai), simplicité (Live Home 3D, SketchUp), mise en page liée (LayOut), rendu web partageable (That Open, Cedreo).

---

## 6. Recommandations pour le pilotage par IA

### 6.1 Principes

1. **Commandes sémantiques, pas de clics.** Chaque outil MCP manipule le modèle (objets, relations, paramètres), jamais l'interface.
2. **Lecture et écriture symétriques.** Tout ce que l'IA peut créer, elle peut le relire en JSON structuré, avec des identifiants stables.
3. **Transactions.** Un lot de commandes est appliqué ou annulé en bloc ; chaque lot est une entrée d'historique nommée et annulable.
4. **Mode simulation.** `dry_run` renvoie le différentiel et les violations de règles sans modifier le projet.
5. **Retour visuel.** Chaque modification peut renvoyer une image (plan, élévation, perspective) pour que l'IA se contrôle.
6. **Garde-fous.** Suppression et écrasement soumis à confirmation ; profils lecture seule / écriture ; journal complet.
7. **Mode sans interface.** Le moteur tourne sans fenêtre (serveur, intégration continue), ce que l'outil étudié ne sait pas faire.

### 6.2 Commandes à exposer

| Famille | Outils MCP proposés |
|---|---|
| Projet | `project.create`, `project.open`, `project.info`, `project.set_units`, `level.add`, `level.list`, `level.set_height` |
| Lecture | `model.query` (filtre par type, niveau, pièce, phase), `object.get`, `room.list`, `model.summary`, `selection.get` |
| Murs | `wall.create` (points, type, hauteur, phase), `wall.update`, `wall.split`, `wall.join`, `wall.set_layers`, `walltype.list`, `walltype.create`, `lining.add` (doublage) |
| Ouvertures | `opening.add` (mur hôte, position, type, dimensions, allège, sens), `opening.update`, `opening.move` |
| Pièces | `room.detect`, `room.set_type`, `room.set_finish`, `room.divide`, `lot.create`, `lot.assign_rooms` |
| Sols, plafonds, escaliers | `floor.set_buildup`, `ceiling.create`, `ceiling.drop`, `stair.create`, `slab_opening.create` |
| Toiture | `roof.auto`, `roofplane.create`, `roofwindow.add` |
| Phases | `phase.set` (existant, démoli, neuf), `phase.view` (état des lieux, démolition, projet, superposé) |
| Équipements | `electrical.place`, `electrical.auto_place` (règle), `electrical.link`, `circuit.assign`, `panel.generate`, `plumbing.place`, `hvac.place` |
| Cuisine et bains | `cabinet.place`, `cabinet.run` (linéaire automatique), `countertop.generate`, `fixture.place` |
| Bibliothèque | `library.search`, `library.place`, `library.import` |
| Matériaux | `material.search`, `material.apply` (portée), `style.apply` (palette) |
| Annotations | `dimension.auto`, `dimension.add`, `label.add`, `text.add`, `schedule.create` |
| Surfaces et règles | `area.compute` (SHAB, Carrez, SDP, emprise), `rules.check` (NF C 15-100, PMR, escalier), `rules.explain` |
| Métrés et prix | `takeoff.compute` (par phase, lot, pièce), `estimate.build`, `pricebook.sync` (Dolibarr), `estimate.export` |
| Vues et rendus | `view.plan`, `view.elevation`, `view.section`, `view.camera`, `render.image`, `render.panorama` |
| Planches | `sheet.create` (format, cartouche), `sheet.place_view` (échelle), `sheet.export_pdf`, `dossier.generate` (permis, DP, acquéreur) |
| Import | `import.image_underlay` (mise à l'échelle par deux points), `import.pdf`, `import.dxf`, `import.ifc`, `import.scan`, `trace.walls_from_underlay` |
| Export | `export.ifc`, `export.dxf`, `export.gltf`, `export.pdf`, `export.csv` |
| Historique | `tx.begin`, `tx.commit`, `tx.rollback`, `history.list`, `history.undo`, `snapshot.create`, `snapshot.diff` |

Ressources MCP utiles en complément : schéma du modèle, catalogue des types et des règles, journal des modifications.

### 6.3 Formats d'entrée

| Entrée | Traitement proposé | Difficulté | Priorité |
|---|---|---|---|
| Texte libre (« T3 de 62 m², cuisine ouverte ») | L'IA produit un programme de pièces puis des commandes ; esquisse par bulles avant murs | Faible | MVP |
| Liste de mesures dictée sur site | Saisie pièce par pièce (longueurs, diagonales), fermeture du contour contrôlée | Faible | MVP |
| Plan PDF vectoriel | Extraction des traits, détection des murs et ouvertures, mise à l'échelle par une cote connue | Moyenne | V1 |
| Plan scanné ou photo de plan | Fond de plan + vectorisation assistée par vision, validation humaine mur par mur | Moyenne | V1 |
| Croquis à main levée | Interprétation par l'IA (topologie + cotes écrites), redressement orthogonal | Moyenne | V1 |
| Scan LiDAR (iPhone / iPad) | Import d'un relevé de pièces paramétrique ou d'un nuage de points ; assemblage des pièces et des niveaux | Moyenne à forte | V1 |
| Photos de la pièce | Ambiance, matériaux, repérage d'équipements ; pas de métrique fiable sans référence | Forte | V2 |
| DXF / DWG d'architecte ou de géomètre | Conversion des calques en murs et ouvertures | Moyenne | V1 |
| IFC existant | Import direct | Faible | MVP |

Le relevé mobile de l'éditeur étudié détecte murs, portes, fenêtres et hauteurs mais pas les retombées, traite un niveau à la fois, et annonce une précision allant de quelques millimètres à quelques centimètres [18] : prévoir la même prudence et la correction au télémètre.

### 6.4 Boucle d'échange

1. **Comprendre** : l'IA lit le résumé du modèle (`model.summary`) et la demande.
2. **Proposer** : elle soumet un plan d'action en clair, puis un lot de commandes en simulation.
3. **Contrôler** : le moteur renvoie différentiel, règles violées, image de la zone modifiée.
4. **Valider** : l'utilisateur accepte, corrige ou refuse (en mode simple : un bouton ; en mode avancé : édition du lot).
5. **Appliquer** : transaction validée, entrée d'historique nommée.
6. **Rendre compte** : surfaces, métrés et coût mis à jour ; écart par rapport à l'état précédent.

En mode simple, l'IA est l'interface principale ; en mode avancé, elle agit comme un assistant à côté des outils manuels, sur le même modèle.

---

## 7. Points à vérifier avec la licence d'essai (boîte noire)

Préalables :
- [ ] Lire le contrat de licence de l'essai : vérifier qu'il n'interdit pas l'usage à des fins d'analyse concurrentielle ou de comparaison. Si c'est le cas, s'en tenir aux vidéos et à la documentation.
- [ ] Rappel : l'essai ne permet ni d'enregistrer, ni d'imprimer, ni d'exporter [3][4]. Tout ce qui touche aux fichiers produits ne pourra pas être observé.
- [ ] Tenir un journal d'observation (date, version, geste, résultat) rédigé avec nos mots ; aucune capture d'icône ni de texte d'interface dans nos livrables.
- [ ] Séparer les rôles : la personne qui observe ne code pas le module correspondant.

Projet et interface :
- [ ] Création d'un projet métrique : unités, précision, échelles proposées.
- [ ] Organisation de l'écran : outils parents et enfants, barre d'édition contextuelle, panneaux latéraux.
- [ ] Différences d'interface réelles entre Home Designer et Premier (même coque avec outils masqués, ou logiciels distincts ?).
- [ ] Langues disponibles.

Murs et pièces :
- [ ] Ligne de référence du mur (axe, face, couche porteuse) et effet sur les cotes.
- [ ] Résolution des jonctions en T, en L, en angle quelconque, entre types différents.
- [ ] Tolérance de connexion automatique et moyen de la contourner.
- [ ] Comportement d'un mur déplacé : les murs attachés suivent-ils, les pièces se recalculent-elles ?
- [ ] Définition d'une pièce : séparateurs invisibles, pièce ouverte, pièce sur deux niveaux.
- [ ] Surface affichée : mesurée au nu intérieur, à l'axe ou à l'extérieur ? Effet de la hauteur sous plafond ?
- [ ] Liste des types de pièces et propriétés héritées.

Ouvertures et escaliers :
- [ ] Paramètres d'une porte et d'une fenêtre ; règles d'accrochage à la pose ; conflits (porte sur une jonction).
- [ ] Génération d'un escalier entre deux niveaux : calcul du nombre de marches, trémie, garde-corps.

Toiture :
- [ ] Directives de toit portées par les murs et résultat sur un plan en L.
- [ ] Passage du toit automatique à l'édition manuelle.

Rénovation :
- [ ] Workflow réel existant / démoli / neuf : calques, hachures, fichier de référence. Existe-t-il un attribut par objet ?
- [ ] Peut-on obtenir un métré séparé démolition / neuf ?

Électricité, plomberie, CVC :
- [ ] Règle exacte du placement automatique des prises (pas, pièces concernées).
- [ ] Nature d'une liaison : simple trait ou relation exploitable (circuit, nomenclature) ?
- [ ] Existence d'un tableau, de circuits, de puissances.
- [ ] Outils dédiés aux tuyaux et gaines, ou simples traits ?

Cuisine :
- [ ] Génération du plan de travail, des fileurs, des angles ; insertion d'un évier.
- [ ] Élévation de cuisine cotée automatiquement : quelles cotes ?

Cotation et annotations :
- [ ] Points d'accroche de la cotation automatique (faces, axes, ouvertures).
- [ ] Liste des champs automatiques disponibles dans les étiquettes.

Vues et planches :
- [ ] Création d'une coupe : profondeur, mise à jour après modification du modèle.
- [ ] Vue enregistrée : ce qu'elle mémorise exactement.
- [ ] Envoi sur planche : échelles, formats ISO (A0-A4), liaison dynamique.

Métrés :
- [ ] Structure de la liste de matériaux (catégories, unités, arrondis, chutes).
- [ ] Mode de comptage d'un mur multicouche (surface nette ou brute, déduction des ouvertures).

Rendu :
- [ ] Temps et matériel nécessaires au lancer de rayons ; comportement sans carte graphique compatible.

Import :
- [ ] Import d'un PDF et d'une image : procédure de mise à l'échelle.
- [ ] Import DXF : correspondance des calques ; conversion en murs : taux de réussite sur un plan français.

Automatisation :
- [ ] Console de script : lecture seule ou écriture ? Objets accessibles ?
- [ ] Serveur MCP : disponible dans l'essai ? Liste réelle des outils, schémas d'entrée, délais, opérations refusées.
- [ ] Test type : « dessiner un rectangle de 8 × 10 m avec une porte et deux fenêtres » via MCP ; nombre d'appels, durée, fiabilité.
- [ ] Format du retour (rapport JSON, identifiants, coordonnées, unités).

---

## 8. Sources

Éditeur (site, base de connaissances, documentation) :
1. Liste détaillée des fonctions de Premier — https://www.chiefarchitect.com/products/features/ et https://www.chiefarchitect.com/products/compare.html
2. Gamme Home Designer et prix — https://www.homedesignersoftware.com/products/
3. Abonnement Home Designer — https://www.homedesignersoftware.com/software-subscription/
4. Abonnement Premier — https://www.chiefarchitect.com/software-subscription/
5. Comparatif Home Designer / Premier — https://www.homedesignersoftware.com/chief-architect/
6. Nouveautés Home Designer 2026 et 2027 — https://www.homedesignersoftware.com/whats-new/
7. Comparatif des éditions Suite / Architectural / Pro (KB-00084) — https://www.homedesignersoftware.com/support/article/KB-00084/comparing-the-different-home-designer-programs.pdf
8. Premier contre Interiors, arrêt d'Interiors — https://www.chiefarchitect.com/blog/chief-architect-premier-vs-interiors
9. Nouveautés X18 et prix de mise à niveau — https://www.chiefarchitect.com/whats-new/ et https://www.chiefarchitect.com/products/upgrade.html
10. Activation du serveur MCP (KB-03256) — https://www.chiefarchitect.com/support/article/KB-03256/enabling-and-configuring-the-chief-architect-mcp-server.html
13. Guide de migration X17 — https://cloud.chiefarchitect.com/1/pdf/documentation/chief-architect-x17-migration-guide.pdf
14. Objets et liaisons électriques (KB-00608) — https://chiefarchitect.com/support/article/KB-00608/adding-electrical-objects-and-circuits-to-a-plan.html
15. Afficher l'existant dans un plan de rénovation (KB-02208) — https://chiefarchitect.com/support/article/KB-02208/showing-the-as-built-in-a-remodel-plan.html
17. Notes de mise à jour X18 — https://cloud.chiefarchitect.com/1/pdf/documentation/chief-architect-x18-update-notes.pdf
18. Application de relevé As-Built — https://www.chiefarchitect.com/products/as-built/
19. Application 3D Viewer — https://www.chiefarchitect.com/products/3d-viewer/
20. Unités des nouveaux fichiers (KB-00024) — https://chiefarchitect.com/support/article/KB-00024/changing-the-unit-of-measurement-for-new-files.html
21. Double unité sur une cote (KB-00055) — https://www.chiefarchitect.com/support/article/KB-00055/displaying-metric-and-imperial-units-on-a-single-dimension-line.pdf
- Index de la documentation X18 (manuel de référence, non consulté : téléchargement refusé) — https://www.chiefarchitect.com/support/documentation.html?version=28

Forums publics de l'éditeur :
11. Fil sur le service MCP — https://chieftalk.chiefarchitect.com/topic/49922-chief-mcp-service-for-agentic-ai-is-here-now-check-out-this-video/
16. Fils sur existant / démolition — https://chieftalk.chiefarchitect.com/topic/37888-workflow-re-as-builts-and-showing-demolished-added-walls et https://chieftalk.chiefarchitect.com/topic/47476-demolition-plans/
22. Passage à l'abonnement et arrêt des anciens titres — https://hometalk.chiefarchitect.com/topic/9976-home-designer-2026-and-beyond-will-be-subscription-based et https://hometalk.chiefarchitect.com/topic/6205-why-have-the-products-hd-essentials-and-hd-interiors-been-discontinued (titre seul, non lu)
23. Attributs accessibles en script — https://chieftalk.chiefarchitect.com/topic/37480-list-of-callable-ruby-object-attributes

Tiers :
12. Dépôt communautaire d'aides pour le serveur MCP (observation externe) — https://github.com/sam2kb/chief-architect-mcp-toolkit ; article d'un formateur — https://www.rabbittdesign.net/rabbitt-blog/chief-architect-mcp-install-connect-and-train-your-ai-workflowchief-architect-mcp-server-installation-skills
24. Prix Archicad — https://www.myarchitectai.com/blog/archicad-pricing
25. Prix comparés (Revit, Archicad, Vectorworks, SketchUp) — https://www.renderahouse.com/compare/revit-alternative
26. Cedreo : prix et limites — https://fervorstudio.ca/news/cedreo-review-pricing-alternatives/
27. Archicad 30 et MCP en bêta — https://www.constructionindustry.ai/product/graphisoft-archicad-30-mcp-beta-archicad-max/
28. Serveurs MCP pour Revit, Archicad, Blender/Bonsai — https://archgyan.com/mcp-servers-revit-bim-ai-assistants/

Limites de l'étude : le manuel de référence complet (PDF) et la page de comparaison Home Designer n'ont pas pu être chargés ; les vidéos officielles n'ont pas été visionnées ; les prix de Live Home 3D et Planner 5D ne sont pas sourcés ; les rappels réglementaires français de la section 4 ne sont pas sourcés et doivent être vérifiés.
