# Catalogue français (langue source), domaine « phrase » : gabarits de phrases du descriptif des travaux (S11.5).

phrase-list-separator = {", "}
phrase-floor = Sol : { $material }.
phrase-walls = Murs : { $materials }.
phrase-ceiling = Plafond : { $material }.
phrase-equipment = Équipements : { $items }.
phrase-item-times = { $name } ({ $count })
phrase-equipment-plumbing = { $count ->
    [one] un appareil sanitaire
   *[other] { $count } appareils sanitaires
}
phrase-equipment-furniture = { $count ->
    [one] un meuble
   *[other] { $count } meubles
}
phrase-equipment-cabinet = { $count ->
    [one] un meuble de cuisine
   *[other] { $count } meubles de cuisine
}
phrase-equipment-worktop = { $count ->
    [one] un plan de travail
   *[other] { $count } plans de travail
}
phrase-equipment-appliance = { $count ->
    [one] un appareil électroménager
   *[other] { $count } appareils électroménagers
}
phrase-equipment-electrical = { $count ->
    [one] un appareil électrique
   *[other] { $count } appareils électriques
}
phrase-equipment-hvac = { $count ->
    [one] un équipement de chauffage ou de ventilation
   *[other] { $count } équipements de chauffage ou de ventilation
}
phrase-works = Travaux : { $items }.
phrase-works-wall-demolished = { $count ->
    [one] démolition d'un mur
   *[other] démolition de { $count } murs
}
phrase-works-partition-demolished = { $count ->
    [one] dépose d'une cloison
   *[other] dépose de { $count } cloisons
}
phrase-works-door-demolished = { $count ->
    [one] dépose d'une porte
   *[other] dépose de { $count } portes
}
phrase-works-window-demolished = { $count ->
    [one] dépose d'une fenêtre
   *[other] dépose de { $count } fenêtres
}
phrase-works-wall-new = { $count ->
    [one] construction d'un mur
   *[other] construction de { $count } murs
}
phrase-works-partition-new = { $count ->
    [one] pose d'une cloison
   *[other] pose de { $count } cloisons
}
phrase-works-door-new = { $count ->
    [one] pose d'une porte neuve
   *[other] pose de { $count } portes neuves
}
phrase-works-window-new = { $count ->
    [one] pose d'une fenêtre neuve
   *[other] pose de { $count } fenêtres neuves
}
phrase-empty = Aucune finition ni aucun travaux ne sont prévus dans cette pièce.
