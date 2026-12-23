# Catalogue français (langue source), domaine « dossier ». Format Fluent : clé = texte, variables { $nom }.

# Dossier acquéreur (S11.4)
dossier-generate-summary = Assemble le dossier acquéreur en un PDF : page de garde, sommaire, plans existant et projeté, surfaces par lot, descriptif, visuels et diagnostics.
dossier-pdf-title = Dossier acquéreur - { $project }
dossier-title = Dossier acquéreur
dossier-date = Dossier établi le { $date }
dossier-toc = Sommaire
dossier-page = Page { $page } / { $total }
dossier-section-cover = Page de garde
dossier-section-plans = Plans
dossier-section-surfaces = Surfaces par lot
dossier-section-description = Descriptif des travaux
dossier-section-renders = Visuels
dossier-section-diagnostics = Diagnostics
dossier-plan = Plan - { $level }
dossier-plan-existing = Plan existant - { $level }
dossier-plan-projected = Plan projeté - { $level }
dossier-surfaces-lot-head = Lot
dossier-surfaces-habitable = Habitable
dossier-surfaces-carrez = Carrez
dossier-surfaces-floor = Au sol
dossier-surfaces-whole = Ensemble du bien
dossier-surfaces-lot = Lot { $number }
dossier-surfaces-lot-named = Lot { $number } - { $name }
dossier-surfaces-unit = Surfaces en m², état projeté, pièces fermées.
dossier-surfaces-rule-habitable = Surface habitable : { $reference } (règle { $rule }).
dossier-surfaces-rule-carrez = Surface Carrez : { $reference } (règle { $rule }).
dossier-surfaces-unverified = Avertissement : la règle { $rule } n'a pas encore été vérifiée ; la surface qui en dépend est indicative.
dossier-render-ai = Image générée ou retouchée par intelligence artificielle
dossier-render-not-contractual = Image non contractuelle
dossier-diagnostics-on = Validité appréciée au { $date }.
dossier-diagnostics-type = Diagnostic
dossier-diagnostics-date = Réalisé le
dossier-diagnostics-until = Fin de validité
dossier-diagnostics-status = Statut
dossier-diagnostics-no-term = sans limite
dossier-diagnostics-note = Fin de validité exclue. Un diagnostic expiré doit être refait avant la signature.

dossier-section-welcome = Bienvenue
dossier-section-outside = Côté jardin
dossier-section-rooms = Pièces principales
dossier-section-open-house = Maison ouverte
dossier-section-site = Terrain et annexes
dossier-section-notice = Notice descriptive
dossier-section-energy = Énergie
dossier-section-contact = Notes et contact

# Brochure de visite (S11.10)
dossier-preview-summary = Montre une page de la brochure de visite en image, avec la liste des images et des textes modifiables, sans écrire de fichier.
dossier-visit-and = et
dossier-visit-articles = le séjour, le salon, le palier, le dégagement, le couloir, le hall, l'entrée, la cuisine, la salle, la chambre, le bureau, les WC, le WC, la buanderie, le cellier, le dressing, le garage, la cave, les combles, le local, la véranda, la mezzanine, la suite
dossier-visit-quoted = « { $name } »
dossier-visit-months = janvier, février, mars, avril, mai, juin, juillet, août, septembre, octobre, novembre, décembre
dossier-visit-date = { $day } { $month } { $year }
dossier-visit-north = N
dossier-visit-yes = Oui
dossier-visit-no = Non
dossier-visit-facing-n = au nord
dossier-visit-facing-ne = au nord-est
dossier-visit-facing-e = à l'est
dossier-visit-facing-se = au sud-est
dossier-visit-facing-s = au sud
dossier-visit-facing-sw = au sud-ouest
dossier-visit-facing-w = à l'ouest
dossier-visit-facing-nw = au nord-ouest
dossier-visit-level-cellar = Cave
dossier-visit-level-basement = Sous-sol
dossier-visit-level-ground = Rez-de-chaussée
dossier-visit-level-storey = Étage
dossier-visit-level-storey-n = Étage { $n }
dossier-visit-level-attic = Combles

# Titres des pages
dossier-visit-page-cover = Couverture
dossier-visit-page-welcome = Bienvenue
dossier-visit-page-outside = La façade { $facing }
dossier-visit-page-bedrooms = Les chambres
dossier-visit-page-open = La maison ouverte
dossier-visit-page-site = Le terrain
dossier-visit-page-annexes = Les annexes
dossier-visit-page-site-annexes = Le terrain et les annexes
dossier-visit-page-notice = De quoi elle est faite
dossier-visit-page-energy = L'énergie
dossier-visit-page-notes = Vos impressions
dossier-visit-page-short = La maison en bref
dossier-visit-page-plans = Les plans

# Couverture
dossier-visit-kind-house = Maison
dossier-visit-kind-building = Immeuble
dossier-visit-title-with = { $what } avec { $features }
dossier-visit-feature-garden = jardin
dossier-visit-feature-garage = garage
dossier-visit-feature-cellar = cave
dossier-visit-figure-habitable = habitables
dossier-visit-figure-bedrooms = { $count ->
    [one] chambre
   *[other] chambres
}
dossier-visit-figure-garage = de garage
dossier-visit-figure-cellar = de cave
dossier-visit-figure-land = de terrain

# Mentions
dossier-visit-note-cover = Image d'ambiance, non contractuelle.
dossier-visit-note-default = Document de présentation, non contractuel.
dossier-visit-note-surfaces = Surfaces calculées sur le projet, à confirmer par un mesurage. Document non contractuel.
dossier-visit-note-images = Image d'ambiance : mobilier, matières, gouttières et jardin sont des suggestions. Document non contractuel.
dossier-visit-note-furniture = Mobilier et matières à titre d'exemple. Document non contractuel.
dossier-visit-note-plan = Plan meublé à titre d'exemple. L'emprise des escaliers n'est pas comptée dans les surfaces habitables. Document non contractuel.
dossier-visit-note-notice = Notice descriptive établie d'après le projet, non contractuelle.
dossier-visit-note-ai = Image générée ou retouchée par intelligence artificielle.
dossier-visit-legal-surface = Surface habitable selon { $reference }, calculée sur le projet et à confirmer par un mesurage.
dossier-visit-legal-date = Document établi le { $date }.

# Présentation
dossier-visit-welcome-lead = Ce livret vous aide à vous représenter la maison : pièce par pièce, avec ses plans, ses surfaces et ce qui la compose.
dossier-visit-levels = { $count ->
    [one] La maison est de plain-pied.
   *[other] La maison compte { $count } niveaux habitables.
}
dossier-visit-levels-cellar = { $count ->
    [one] La maison compte un niveau habitable, posé sur un sous-sol.
   *[other] La maison compte { $count } niveaux habitables, posés sur un sous-sol.
}
dossier-visit-entrance = L'entrée est { $facing } et s'ouvre sur { $room }.
dossier-visit-level-rooms = { $level } : { $rooms }.
dossier-visit-works-kept = Déjà en place : { $items }.
dossier-visit-works-new = Prévu dans le projet : { $items }.
dossier-visit-outside-lead = La façade tournée { $facing }.
dossier-visit-outside-depth = De ce côté, le terrain s'étend sur { $depth } devant la maison.
dossier-visit-outside-land = La parcelle mesure { $area } en tout.
dossier-visit-bay-open = Une baie de { $size } s'ouvre sur l'extérieur.
dossier-visit-open-lead = Sans toiture ni plafond, pour voir d'un coup d'œil comment les pièces s'enchaînent.

# Pièces
dossier-visit-lead-living-entrance = On entre directement dans la pièce à vivre.
dossier-visit-lead-living = La pièce à vivre de la maison.
dossier-visit-lead-bedrooms-same = { $count } chambres de même taille, { $area } chacune.
dossier-visit-lead-bedrooms = { $count } chambres, de { $min } à { $max }.
dossier-visit-lead-new-room = Une pièce entièrement créée par le projet.
dossier-visit-lead-worktop = { $length } de plan de travail.
dossier-visit-lead-area = Une pièce de { $area }.
dossier-visit-light = { $count ->
    [one] La lumière entre { $facings }.
   *[other] La lumière entre par { $count } ouvertures : { $facings }.
}
dossier-visit-room-light = { $room } reçoit la lumière { $facings }.
dossier-visit-rooms-light = Toutes reçoivent la lumière { $facings }.
dossier-visit-through = La pièce traverse la maison d'une façade à l'autre.
dossier-visit-neighbours = Une porte la relie directement à : { $rooms }.
dossier-visit-stair-here = L'escalier part de cette pièce.
dossier-visit-equipment = Équipement : { $items }.
dossier-visit-fact-area = Surface
dossier-visit-fact-dimensions = Dimensions
dossier-visit-fact-height = Hauteur sous plafond
dossier-visit-fact-worktop = Plan de travail
dossier-visit-fact-habitable = Surface habitable
dossier-visit-fact-level-habitable = Total habitable
dossier-visit-fact-rooms = Pièces
dossier-visit-fact-land = Terrain
dossier-visit-fact-floor = Surface au sol
dossier-visit-fact-counted = Comptée dans l'habitable
dossier-visit-height-range = de { $min } à { $max }

# Plans, terrain
dossier-visit-plan-of = Plan : { $level }
dossier-visit-plan-legend = { $number }. { $room }, { $area }
dossier-visit-plan-text = { $count ->
    [one] Une seule pièce : { $rooms }.
   *[other] { $count } pièces à ce niveau : { $rooms }.
}
dossier-visit-site-lead = { $area } de terrain.
dossier-visit-site-house = La maison occupe { $size } au sol, murs compris.
dossier-visit-site-networks = Arrivées repérées sur la parcelle : { $networks }.
dossier-visit-network-water = eau
dossier-visit-network-electricity = électricité
dossier-visit-network-gas = gaz
dossier-visit-network-sewer = assainissement
dossier-visit-network-telecom = télécommunications
dossier-visit-the-house = La maison
dossier-visit-access = Accès

# Version courte
dossier-visit-short-annex = { $room } : { $area } au sol.
dossier-visit-short-level = { $level }, { $area } habitables
dossier-visit-short-works = Le projet
dossier-visit-short-build = La construction
dossier-visit-label-text = { $label } : { $text }

# Énergie
dossier-visit-energy-official = Le DPE classe la maison en { $class }.
dossier-visit-energy-official-text = Résultat du DPE : { $result }.
dossier-visit-energy-official-plain = Un DPE est joint au projet.
dossier-visit-energy-official-title = Diagnostic de performance énergétique officiel
dossier-visit-energy-dates = Réalisé le { $date }. Fin de validité : { $until }. Le document complet est remis avec le dossier de vente.
dossier-visit-energy-no-term = non précisée
dossier-visit-energy-target = L'objectif après travaux est la classe { $class }.
dossier-visit-energy-not-diagnosis = Ce n'est pas un diagnostic
dossier-visit-energy-target-note = Cette lettre est un objectif donné par le vendeur. Seul un diagnostiqueur certifié peut établir le DPE, qui est remis avec le dossier de vente.
dossier-visit-energy-none = Aucun DPE n'est joint à ce document.
dossier-visit-energy-none-title = Demandez le diagnostic
dossier-visit-energy-none-note = Le DPE est établi par un diagnostiqueur certifié et remis avec le dossier de vente.
dossier-visit-ask-title = À demander pendant la visite
dossier-visit-ask-energy = Énergie
dossier-visit-ask-energy-text = Le mode de chauffage et les factures de l'année passée. L'isolation des combles, des murs et du plancher.
dossier-visit-ask-works = Travaux
dossier-visit-ask-works-text = Ce qui est déjà fait, ce qui est compris dans le prix et la date de fin.
dossier-visit-ask-land = Terrain
dossier-visit-ask-land-text = Les limites, les servitudes et ce qu'il est permis de construire.
dossier-visit-ask-budget = Budget
dossier-visit-ask-budget-text = La taxe foncière, les frais d'acquisition et les diagnostics obligatoires.
dossier-visit-contact-title = Pour revenir ou poser une question
dossier-visit-contact-name = Votre contact
dossier-visit-contact-phone = Téléphone
dossier-visit-contact-email = Courriel

# Notice descriptive
dossier-visit-notice-legend = Chaque élément porte son état. Conservé : déjà en place. Créé : prévu dans le projet. À préciser : à demander au vendeur.
dossier-visit-state-kept = Conservé
dossier-visit-state-new = Créé
dossier-visit-state-both = Conservé et créé
dossier-visit-state-unknown = À préciser
dossier-visit-lot-structure = Structure et enveloppe
dossier-visit-lot-openings = Portes et fenêtres
dossier-visit-lot-interior = Intérieur
dossier-visit-lot-kitchen = Cuisine
dossier-visit-lot-bathroom = Sanitaires
dossier-visit-lot-services = Eau et électricité
dossier-visit-lot-heating = Chauffage
dossier-visit-item-walls = Murs extérieurs
dossier-visit-item-cellar-walls = Murs du sous-sol
dossier-visit-item-floors = Planchers
dossier-visit-item-roof = Toiture
dossier-visit-item-covering = Couverture
dossier-visit-item-insulation = Isolation
dossier-visit-item-outer-doors = Portes extérieures
dossier-visit-item-bays = Portes-fenêtres
dossier-visit-item-windows = Fenêtres
dossier-visit-item-inner-doors = Portes intérieures
dossier-visit-item-shutters = Volets
dossier-visit-item-glazing = Vitrage
dossier-visit-item-partitions = Murs intérieurs et cloisons
dossier-visit-item-stairs = Escaliers
dossier-visit-item-finishes = Sols
dossier-visit-item-cabinets = Meubles de cuisine
dossier-visit-item-worktop = Plan de travail
dossier-visit-item-appliances = Appareils
dossier-visit-item-hot-water = Eau chaude
dossier-visit-item-plumbing = Plomberie
dossier-visit-item-board = Tableau électrique
dossier-visit-item-sockets = Prises
dossier-visit-item-safety = Sécurité
dossier-visit-item-ventilation = Ventilation
dossier-visit-item-ev = Véhicule électrique
dossier-visit-item-heating = Mode de chauffage
dossier-visit-missing-covering = Matériau et année de pose à indiquer.
dossier-visit-missing-insulation = Murs, combles et plancher bas : nature et épaisseur à indiquer.
dossier-visit-missing-glazing = Simple ou double, année de pose à indiquer.
dossier-visit-missing-finishes = Revêtements à indiquer.
dossier-visit-missing-heating = Énergie, appareils et date d'installation à indiquer.
dossier-visit-wall-plain = { $material }, { $thickness }.
dossier-visit-wall-layers = { $material } de { $thickness }, avec { $others }. Épaisseur totale : { $total }.
dossier-visit-wall-thickness = Épaisseur : { $total }.
dossier-visit-floors = { $count ->
    [one] Un niveau. Épaisseur du plancher : { $thickness }.
   *[other] { $count } niveaux. Épaisseur des planchers : { $thickness }.
}
dossier-visit-roof-gable = Deux pans à { $pitch }°, débord de { $overhang } au-dessus des façades.
dossier-visit-roof-hip = Quatre pans à { $pitch }°, débord de { $overhang } au-dessus des façades.
dossier-visit-roof-windows = { $count ->
    [one] Une fenêtre de toit.
   *[other] { $count } fenêtres de toit.
}
dossier-visit-roof-dormers = { $count ->
    [one] Une lucarne.
   *[other] { $count } lucarnes.
}
dossier-visit-layer = { $material } de { $thickness }
dossier-visit-insulation-walls = Murs extérieurs : { $layers }. Combles et plancher bas à indiquer.
dossier-visit-insulation-part = Une partie des murs extérieurs : { $layers }. Le reste est à indiquer.
dossier-visit-size-count = { $count } de { $size }
dossier-visit-bay = Baie de { $size }, { $facing }.
dossier-visit-outer-door = Porte de { $size }, { $facing } ({ $level }).
dossier-visit-windows = { $count ->
    [one] Une fenêtre : { $sizes }.
   *[other] { $count } fenêtres : { $sizes }.
}
dossier-visit-inner-doors = { $count ->
    [one] Une porte : { $sizes }.
   *[other] { $count } portes : { $sizes }.
}
dossier-visit-shutters = { $count ->
    [one] Un volet.
   *[other] { $count } volets.
}
dossier-visit-stair-straight = Escalier droit de { $width } de large, { $risers } marches ({ $from } vers { $to }).
dossier-visit-stair-turning = Escalier tournant de { $width } de large, { $risers } marches ({ $from } vers { $to }).
dossier-visit-floor-finish = { $material } : { $rooms }.
dossier-visit-cabinets-low = { $length } de meubles bas et colonnes.
dossier-visit-cabinets-high = { $length } de meubles hauts.
dossier-visit-worktop = { $length } de long, { $thickness } d'épaisseur.
dossier-visit-worktop-material = { $material }, { $length } de long, { $thickness } d'épaisseur.
dossier-visit-thing-width = { $thing } de { $width }
dossier-visit-thing-count = { $count } { $thing }
dossier-visit-room-count = { $room } : { $count }
dossier-visit-water-heater = Ballon électrique ({ $room }).
dossier-visit-plumbing = Réseaux tracés : { $networks }.
dossier-visit-pipe-cold = eau froide
dossier-visit-pipe-hot = eau chaude
dossier-visit-pipe-waste = évacuation
dossier-visit-board = { $count ->
    [one] Un circuit protégé.
   *[other] { $count } circuits protégés séparément.
}
dossier-visit-board-room = { $count ->
    [one] Un circuit protégé ({ $room }).
   *[other] { $count } circuits protégés séparément ({ $room }).
}
dossier-visit-data-sockets = { $count ->
    [one] Une prise de télévision ou de réseau.
   *[other] { $count } prises de télévision ou de réseau.
}
dossier-visit-smoke = { $count ->
    [one] Un détecteur de fumée : { $rooms }.
   *[other] { $count } détecteurs de fumée : { $rooms }.
}
dossier-visit-ventilation = Extraction mécanique : { $rooms }.
dossier-visit-ev-charger = Point de recharge.
dossier-visit-heating-outlet = sortie électrique pour appareil de chauffage
