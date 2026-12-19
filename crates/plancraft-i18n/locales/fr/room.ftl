# Catalogue français (langue source), domaine « room ». Format Fluent : clé = texte, variables { $nom }.

room-detect-summary = Recalcule les pièces d'un niveau depuis les murs, cloisons et doublages en gardant les identifiants.
room-update-summary = Modifie le nom, l'usage ou la couleur d'une pièce.
room-restore-summary = Remet les pièces d'un niveau telles qu'elles étaient (annulation).
room-list-summary = Liste les pièces avec leur nom, leur usage, leur contour et leur état.
room-label-style-summary = Règle les étiquettes de pièces d'une vue : champs affichés, police, taille en mm papier et cadre.
room-label-move-summary = Place l'étiquette d'une pièce en un point de la pièce, ou la remet en position automatique.
room-label-restore-summary = Remet les styles d'étiquettes de pièces tels qu'ils étaient (annulation).
room-label-list-summary = Liste les étiquettes de pièces avec leur position et leurs lignes de texte.
room-default-name = Pièce { $n }
room-usage-living = Séjour
room-usage-dining = Salle à manger
room-usage-kitchen = Cuisine
room-usage-bedroom = Chambre
room-usage-office = Bureau
room-usage-bathroom = Salle de bains
room-usage-shower-room = Salle d'eau
room-usage-wc = WC
room-usage-hallway = Dégagement
room-usage-entrance = Entrée
room-usage-laundry = Buanderie
room-usage-storage = Cellier
room-usage-dressing = Dressing
room-usage-garage = Garage
room-usage-cellar = Cave
room-usage-attic = Combles
room-usage-technical-room = Local technique
room-usage-veranda = Véranda
room-usage-other = Autre
# Nombre de pièces (S22.1/REQ-03) : pluriel CLDR, 0 et 1 au singulier en français.
room-count =
    { $count ->
        [one] { $count } pièce
       *[other] { $count } pièces
    }

# Caractéristiques thermiques (S19.3)
room-set-heated-summary = Indique si des pièces sont chauffées ou non.
