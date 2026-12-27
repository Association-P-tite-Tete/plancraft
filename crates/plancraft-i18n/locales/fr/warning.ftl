# Catalogue français (langue source), domaine « warning ». Format Fluent : clé = texte, variables { $nom }.

warning-asset-missing = Une ressource du projet est absente du fichier : { $asset_id }.
warning-poses-off-face = Éléments à reposer contre leur mur : { $count }. Voyez le panneau Conformité, ou lancez lining.refit.
warning-recovery-available = Une sauvegarde de récupération plus récente que le fichier existe ({ $at }).
warning-autosave-failed = La sauvegarde de récupération n'a pas pu être écrite : { $detail }.
warning-archive-failed = La version précédente n'a pas pu être archivée : { $detail }.
warning-room-not-closed = Pièce non fermée : ses limites ne ferment plus l'espace.
warning-floor-step = Ressaut de { $height } mm entre deux pièces voisines.
warning-rule-unverified = La règle « { $rule_id } » n'est pas encore vérifiée sur le texte officiel.
warning-translation-missing = Le résumé de la règle « { $rule_id } » n'est pas traduit : il est affiché dans la langue du pays.
warning-existing-building-only = La règle « { $rule_id } » vise les travaux sur un bâtiment existant ; le projet est déclaré neuf.
warning-thermal-existing-insulation = Parois existantes isolées, sous le minimum ou de résistance inconnue, non contrôlées : { $count }. Si leur isolant fait partie des travaux, dessinez-le en doublage neuf ou marquez la paroi neuve.
warning-thermal-altitude-unknown = Altitude du chantier inconnue : contrôle fait avec les exigences sous { $altitude } m, moins fortes. Renseignez l'altitude du terrain.
warning-profile-missing = Le projet n'a pas de profil réglementaire : toutes les règles ont été appliquées.
warning-elec-outside-room = L'appareil électrique { $device_id } n'est dans aucune pièce.
warning-elec-light-without-control = Le point lumineux { $device_id } n'a aucune commande.
warning-viewport-clipped = La vue déborde du cadre de la fenêtre « { $viewport_id } » à cette échelle : elle est rognée au cadre.
warning-marker-name-hidden = Le nom du repère « { $name } » est trop grand pour la fenêtre « { $viewport_id } » : il n'est pas dessiné. Agrandissez la fenêtre ou raccourcissez le nom.
warning-price-missing = Ligne sans prix : comptée à zéro.
warning-price-not-found = Prix demandé introuvable dans le bordereau.
warning-unit-mismatch = Le prix n'a pas l'unité de la ligne : ligne comptée à zéro.
warning-price-from-library = Prix pris dans la bibliothèque, pas encore copié dans le projet.
warning-fixture-overlaps-wall = L'appareil sanitaire { $fixture_id } chevauche le mur { $wall_id }.
warning-block-no-host = L'élément mural { $object_id } du bloc n'a pas de mur proche : il est posé sans accroche.
warning-roof-simplified = Le contour des murs n'est pas un rectangle : la toiture couvre son rectangle englobant.
warning-dormer-out-of-plane = Une lucarne sort de son pan depuis le dernier changement : elle n'est pas dessinée.
warning-dormer-wall-missing = Une lucarne pendante n'a plus de mur de façade sous elle depuis le dernier changement.
warning-opening-out-of-plane = Une fenêtre de toit sort de son pan depuis le dernier changement : elle n'est pas dessinée.
warning-framing-not-sized = Sections de charpente non dimensionnées : elles doivent être validées par un professionnel.
warning-framing-partial = Des travées n'ont pas reçu de fermette (aile en retour ou pignon) : charpente partielle.
warning-cutout-too-close-to-edge = Découpe à { $distance } mm du bord du plan de travail, sous le minimum de { $min } mm.
warning-cutout-outside-worktop = Une découpe sort du plan de travail : ses meubles ont changé.
warning-cutout-reduced = Découpe réduite faute de place : { $width } × { $depth } mm au lieu de { $usual_width } × { $usual_depth } mm.
warning-worktop-too-long = Morceau de plan de travail de { $length } mm, plus long que les { $max_length } mm du matériau : joint proposé.
warning-profile-not-rental = Le profil réglementaire du projet n'est pas « location » : le contrôle de décence est donné à titre indicatif.
warning-local-rules-to-check = Critère national seulement : le règlement sanitaire départemental peut être plus strict, à vérifier.
warning-individual-leases-not-covered = Une colocation à baux individuels a ses propres critères, que ce contrôle ne couvre pas.
warning-symbol-fallback = Le symbole « { $kind } » manque au jeu { $set } : symbole français utilisé.
warning-nothing-evaluated = Aucune règle n'a pu être comparée au projet : l'absence d'écart ne dit rien de sa conformité.
warning-no-regulatory-check = Projet sans pays : aucune règle réglementaire n'a été vérifiée, seulement des conseils d'ergonomie.
warning-height-assumed = Pièce sans plafond défini : hauteur du niveau prise par défaut.
warning-rule-missing-for-country = Aucune règle de surface habitable pour ce pays : surfaces au sol seulement.
warning-roof-sides-ignored = La toiture ne peut pas suivre le contour des murs : ses réglages par côté ne s'appliquent pas.
warning-room-usage-undefined = Usage non défini : { $rooms }. Seul le minimum commun à toutes les pièces y est proposé. Choisissez leur usage, puis recommencez.
warning-bathroom-zones-unchecked = { $rooms } : les distances autour de la douche et de la baignoire ne sont pas contrôlées. Vérifiez l'emplacement des appareils proposés.
warning-insufficient-wall-space = Pas assez de mur libre dans « { $room } » : seuls les appareils qui tiennent ont été posés.
warning-elec-rule-missing = Aucune règle « { $rule_id } » pour le pays du projet.
warning-thermal-data-missing = Donnée thermique manquante : une couche sans λ ni R, une toiture sans couches, ou une menuiserie sans Uw.
warning-thermal-indicative = Rapport indicatif : les ponts thermiques ne sont pas comptés. Il ne remplace ni une étude thermique ni un DPE.
warning-thermal-surface-unverified = Les résistances superficielles comprises dans R et U n'ont pas encore été vérifiées sur le texte officiel.
warning-thermal-room-open = La pièce « { $name } » n'a plus tous ses murs, après une démolition ou un effacement : elle est comptée comme l'extérieur. Si elle est conservée, dessinez les murs qui la ferment.
warning-thermal-room-unclosed = La pièce « { $name } » n'est pas fermée par des murs : elle est comptée avec son dernier contour. Fermez ses murs pour un bilan juste ; si elle n'existe plus, supprimez-la : ce contour fausse le bilan.
warning-thermal-resistance-thickness = La résistance de « { $material_id } » est donnée sans épaisseur et sert à des couches d'épaisseurs différentes : précisez l'épaisseur, ou donnez λ.
warning-ventilation-usage-undefined = { $lot ->
        [none] Pièces
       *[other] Lot { $lot }, pièces
    } sans usage, non contrôlées : { $rooms }. Choisissez leur usage : le nombre de pièces principales fixe les débits exigés.
warning-ventilation-no-main-room = { $lot ->
        [none] Aucune pièce principale
       *[other] Lot { $lot } : aucune pièce principale
    } (séjour, chambre, bureau) : les débits exigés sont ceux d'un logement d'une pièce. Vérifiez l'usage des pièces.
warning-ventilation-no-kitchen = { $lot ->
        [none] Aucune cuisine
       *[other] Lot { $lot } : aucune cuisine
    } : son extraction n'est pas contrôlée. Une cuisine ouverte sur le séjour doit aussi avoir une sortie d'air.
warning-ventilation-open-bedroom = { $lot ->
        [none] Aucune chambre
       *[other] Lot { $lot } : aucune chambre
    } : { $rooms } compte pour une pièce principale. Un séjour ouvert sur une chambre compte pour deux, avec des débits plus élevés.
warning-ventilation-rooms-without-lot = Pièces hors lot, non contrôlées : { $rooms }. Rattachez-les à leur logement.
warning-ventilation-no-dwelling = Aucun logement à contrôler : toutes les pièces sont dans des lots d'un autre type.
warning-ventilation-room-open = La pièce « { $name } » n'a plus tous ses murs : sa ventilation n'est pas contrôlée. Si elle est conservée, dessinez les murs qui la ferment.
