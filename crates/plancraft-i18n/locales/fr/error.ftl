# Catalogue français (langue source), domaine « error ». Format Fluent : clé = texte, variables { $nom }.

error-command-not-found = La commande « { $name } » n'existe pas.
error-command-duplicate = Une commande nommée « { $name } » est déjà enregistrée.
error-invalid-command-name = Le nom de commande « { $name } » est invalide : il doit être de la forme domaine.verbe, en minuscules.
error-invalid-input = Entrée invalide pour la commande « { $command } » (champ « { $field } »).
error-invalid-output = La commande « { $command } » a produit une sortie invalide.
error-template-not-found = Le gabarit « { $template_id } » n'existe pas.
error-sample-unavailable = Le projet d'exemple n'est pas disponible ({ $detail }).
error-invalid-project = Le fichier de projet est invalide (champ « { $field } »).
error-schema-too-new = Ce projet a été enregistré par une version plus récente de PlanCraft (format { $found }, version prise en charge : { $supported }).
error-doc-not-found = Le document « { $doc } » n'est pas ouvert.
error-file-not-found = Le fichier « { $path } » est introuvable.
error-file-corrupted = Le fichier « { $path } » est endommagé : il ne peut pas être ouvert.
error-io-error = Erreur d'accès au fichier « { $path } ».
error-export-too-large = Le fichier dépasserait { $max_bytes } octets ({ $bytes } octets), même avec les textures réduites au plus petit.
error-path-reserved = Ce dossier sert aux sauvegardes automatiques de PlanCraft, qui en efface les fichiers : enregistrez le projet ailleurs.
error-path-required = Indiquez le fichier où enregistrer le projet.
error-asset-too-large = La ressource est trop grosse ({ $size } octets, maximum { $max }).
error-unsupported-media-type = Type de fichier non pris en charge : { $media_type }.
error-asset-not-found = La ressource « { $asset_id } » n'existe pas dans ce projet.
error-asset-in-use = La ressource « { $asset_id } » est encore utilisée.
error-nothing-to-undo = Il n'y a rien à annuler.
error-nothing-to-redo = Il n'y a rien à rétablir.
error-op-not-found = L'opération « { $op_id } » n'est pas dans l'historique : rien n'a été annulé.
error-replay-failed = Le rejeu a échoué à l'opération « { $op_id } » ({ $cause }).
error-no-open-group = Aucun groupe d'opérations n'est ouvert.
error-archive-not-found = L'archive « { $archive_id } » n'existe pas.
error-level-not-found = Le niveau « { $level_id } » n'existe pas.
error-level-overlap = Le niveau « { $name } » chevaucherait le niveau « { $other } ».
error-level-name-taken = Un niveau s'appelle déjà « { $name } ».
error-level-not-empty = Le niveau « { $name } » contient { $objects } objet(s) : confirmez la suppression.
error-last-level = Le niveau « { $name } » est le seul du projet : il ne peut pas être supprimé.
error-view-name-taken = Une vue nommée « { $name } » existe déjà.
error-roof-view-not-saved = Le plan de toiture ne s'enregistre pas comme vue : affichez d'abord le niveau à garder.
error-view-not-found = La vue « { $view_id } » n'existe pas.
error-style-not-found = Le style « { $style_id } » n'existe pas.
error-invalid-scale = Échelle « { $scale } » invalide : écrire 1:50 (de 1:1 à 1:100000).
error-object-not-found = L'objet « { $object_id } » n'existe pas.
error-invalid-json = JSON invalide : { $detail }
error-invalid-script = Script invalide : { $detail }
error-invalid-reference = Référence inconnue : { $reference }
error-wall-not-found = Le mur « { $wall_id } » n'existe pas.
error-invalid-section-line = La ligne de coupe doit avoir au moins deux points distincts (à plus de { $min_distance } mm l'un de l'autre).
error-wall-too-short = Mur trop court ({ $length } mm) : deux points doivent être à au moins 1 mm.
error-walltype-not-found = Le type de mur « { $walltype_id } » n'existe pas.
error-walltype-in-use = Le type « { $name } » est utilisé par { $walls } mur(s).
error-material-not-found = Le matériau « { $material_id } » n'existe pas.
error-wall-face-not-found = Aucune face de mur ne correspond : le mur « { $wall_id } » n'existe pas.
error-lining-not-found = Le doublage « { $lining_id } » n'existe pas.
error-opening-not-found = L'ouverture « { $opening_id } » n'existe pas.
error-window-not-found = La fenêtre de toit « { $window_id } » n'existe pas.
error-opening-out-of-wall = L'ouverture dépasse du mur ({ $length } mm de long).
error-opening-overlap = L'ouverture chevauche l'ouverture « { $opening_id } » du même mur.
error-wall-too-thin = Mur trop mince ({ $thickness } mm) : il faut au moins { $minimum } mm pour un galandage.
error-niche-too-deep = Niche trop profonde ({ $depth } mm) : le mur ne fait que { $thickness } mm.
error-niche-not-found = Niche « { $niche_id } » introuvable.
error-opening-too-high = Linteau à { $head_height } mm : plus haut que le mur ({ $wall_height } mm).
error-room-not-found = La pièce « { $room_id } » n'existe pas.
error-slab-not-found = Le plancher « { $slab_id } » n'existe pas.
error-floortype-not-found = Le type de plancher « { $floortype_id } » n'existe pas.
error-floortype-in-use = Le type de plancher « { $name } » est utilisé par { $slabs } plancher(s).
error-invalid-polygon = Contour invalide : il doit avoir au moins trois points et ne pas se recouper.
error-invalid-pack = Pack de règles refusé : { $file } ({ $pointer }) : { $detail }.
error-pack-conflict = Un pack de règles pour { $jurisdiction } est déjà chargé.
error-rule-not-found = La règle « { $id } » n'existe pas.
error-rule-missing-for-country = Aucune règle « { $id } » pour le pays { $country } à la date du { $date }.
error-unsupported-schema = Schéma non pris en charge : seul IFC4 est écrit.
error-lot-not-found = Le lot « { $lot_id } » n'existe pas.
error-empty-lot = Le lot « { $number } » n'a aucune pièce fermée : impossible de calculer les tantièmes.
error-no-weighted-area = Toutes les surfaces pondérées sont nulles : aucun tantième à répartir. Donnez un coefficient supérieur à 0.
error-invalid-coefficient = Le coefficient doit être un nombre entre 0 et 100.
error-diagnostic-not-found = Le diagnostic « { $diagnostic_id } » n'existe pas.
error-unknown-diagnostic-type = Le type de diagnostic « { $type } » n'existe pas (amiante, plomb, termites, électricité, gaz, DPE, état des risques, assainissement, mesurage).
error-shape-not-found = La forme de métré « { $shape_id } » n'existe pas.
error-lot-number-taken = Le numéro de lot « { $number } » est déjà pris.
error-point-outside-room = Le point est hors de la pièce « { $room_id } ».
error-opening-outside-slab = La trémie sort du plancher ({ $area_mm2 } mm² hors plancher).
error-stair-not-found = L'escalier « { $stair_id } » n'existe pas.
error-image-too-large = Image trop grande : { $max } pixels de côté au plus.
error-render-unavailable = Aucun moteur de rendu disponible sur cette machine.
error-layer-name-taken = Un calque nommé « { $name } » existe déjà.
error-layer-not-found = Le calque « { $layer_id } » n'existe pas.
error-layer-protected = Le calque « { $layer } » est le calque par défaut d'une catégorie : il ne peut pas être supprimé.
error-layer-locked = Le calque « { $layer } » est verrouillé : ses objets ne peuvent pas être modifiés.
error-unknown-jurisdiction = Aucun pack de règles chargé pour la juridiction « { $jurisdiction } » (packs chargés : { $loaded }).
error-unknown-language = La langue « { $language } » n'est pas livrée (langues : { $allowed }).
error-invalid-profile = Profil réglementaire inconnu : « { $profile } ». Profils possibles : { $allowed }.
error-invalid-date = Date invalide : « { $date } ». Format attendu : AAAA-MM-JJ.
error-template-name-taken = Un gabarit nommé « { $name } » existe déjà.
error-cancelled = La commande a été arrêtée à la demande.
error-input-required = Une validation de l'utilisateur est nécessaire avant d'appliquer la commande.
error-confirmation-declined = La proposition a été refusée : le projet n'a pas changé.
error-invalid-continuation = La reprise de la demande de validation est invalide ou a été modifiée.
error-project-changed = Le projet a changé depuis la demande de validation : une nouvelle demande est posée.
error-test-failure = Échec simulé à l'étape { $step }.
error-parcel-not-closed = Le contour saisi par cotes ne se referme pas : écart de { $gap_mm } mm (tolérance { $tolerance_mm } mm).
error-parcel-not-found = { $source ->
    [cadastre] Aucune parcelle du cadastre ne correspond à « { $query } ».
   *[other] Le projet n'a pas de parcelle.
}
error-parcel-missing = Le projet n'a pas de parcelle : dessinez-la ou importez-la du cadastre avant le plan de masse.
error-invalid-location = Position invalide ({ $field }) : latitude de -90 à 90°, longitude de -180 à 180°, fuseau horaire IANA connu (par exemple Europe/Paris).
error-location-missing = Le projet n'est pas placé sur la carte : donnez sa latitude et sa longitude avant de régler le soleil.
error-feature-not-found = L'élément de terrain « { $feature_id } » n'existe pas.
error-cadastre-unreachable = Le service du cadastre ({ $service }) ne répond pas : vérifiez la connexion à Internet, puis réessayez.
error-invalid-length = Valeur « { $text } » illisible : tape une longueur positive ou un calcul simple, par exemple 350-7 ou 120/2.
error-phase-not-applicable = L'objet « { $object_id } » ne porte pas de phase ici : une pièce suit ses murs, un plancher lié au niveau ou à une pièce ne se supprime pas.
error-device-not-found = L'appareil électrique « { $device_id } » n'existe pas.
error-elec-link-incompatible = Un appareil « { $control } » ne peut pas commander un appareil « { $target } ».
error-link-not-found = La liaison de commande « { $link_id } » n'existe pas.
error-sheet-not-found = La feuille « { $sheet_id } » n'existe pas.
error-viewport-not-found = La fenêtre de vue « { $viewport_id } » n'existe pas.
error-view-in-use = La vue « { $view_id } » est posée sur une feuille : retirez d'abord sa fenêtre de vue.
error-proposal-not-found = Proposition « { $proposal_id } » introuvable.
error-proposal-conflict = La proposition ne s'applique plus au projet modifié : l'étape { $step } ({ $command }) échoue ({ $cause }). Rien n'a été changé.
error-variant-not-found = Variante « { $variant_id } » introuvable.
error-too-many-variants = Le projet a déjà { $max } variantes, principale comprise.
error-variant-name-taken = Une variante s'appelle déjà « { $name } ».
error-cannot-delete-main = La variante principale ne peut pas être supprimée.
error-step-failed = L'étape { $step } ({ $command }) de la proposition échoue ({ $cause }).
error-outside-project = Cette étape agirait hors du projet (bordereau personnel, autre projet, fichier de cet ordinateur, conversion) : faites-la vous-même.
error-step-not-allowed = « { $command } » n'est pas permise ici : une proposition, une suite ou un historique ne lance que des commandes qui modifient le projet.
error-underlay-not-found = Le calque de fond « { $underlay_id } » n'existe pas.
error-underlay-locked = Le calque de fond « { $underlay_id } » est verrouillé : déverrouillez-le pour le caler ou le déplacer.
error-calibration-points-identical = Les deux points de calage sont confondus : choisissez deux points distincts de l'image.
error-no-underlay-here = Aucun fond de plan sous ce point : cliquez sur l'image ou le PDF à mettre à l'échelle.
error-facade-target = Désignez la façade par un mur ou par une direction, l'un des deux seulement, sans pièce ni endroit du mur.
error-page-not-found = La page { $page } n'existe pas (le document en compte { $pages }).
error-invalid-underlay-file = Le fichier du fond de plan est illisible : { $detail }.
error-titleblock-not-found = Le modèle de cartouche « { $titleblock_id } » n'existe pas.
error-unknown-field = Le champ « { $field } » n'est pas un champ libre du cartouche de la feuille.
error-annotation-not-found = L'annotation « { $annotation_id } » n'existe pas.
error-target-not-found = La cible « { $target } » n'existe pas.
error-license-required = Une licence libre déclarée est obligatoire : identifiant SPDX (CC0 ou CC-BY) et auteur.
error-unknown-category = La catégorie « { $category } » n'existe pas : pièces (rooms), portes (doors), fenêtres (windows), appareils électriques (electrical), sanitaires (plumbing), meubles (furniture), électroménager (appliances) ou chauffage et ventilation (hvac).
error-unknown-column = La colonne « { $column } » n'existe pas pour la catégorie « { $category } ».
error-schedule-not-found = La nomenclature « { $schedule_id } » n'existe pas.
error-schedule-not-numbered = La nomenclature « { $schedule_id } » n'a pas de numérotation.
error-table-not-found = Le tableau « { $table_id } » n'est posé sur aucune feuille.
error-unit-mismatch = L'unité du prix ({ $price_unit }) diffère de celle du métré de la catégorie « { $category } » ({ $takeoff_unit }).
error-invalid-csv = Fichier CSV illisible : { $detail }.
error-write-failed = Le fichier « { $path } » n'a pas pu être écrit.
# DXF et DWG (S12.4)
error-invalid-dxf = Le fichier n'est pas un DXF lisible ({ $reason }).
error-dwg-converter-missing = Aucun convertisseur DWG n'est configuré : indiquez son chemin dans les préférences, ou dans la variable { $variable }. Il est appelé ainsi : { $call }.
error-dwg-conversion-failed = La conversion DWG a échoué ({ $reason } : { $detail }).
error-underlay-layer-not-found = Le calque « { $layer } » n'existe pas dans le fond « { $underlay_id } ».
error-underlay-not-calibrated = Le calque de fond « { $underlay_id } » n'est pas calé : calez-le (deux points et leur distance réelle) avant de le décalquer.
error-underlay-not-vector = Le calque de fond « { $underlay_id } » n'est pas une page de PDF : ses cotes ne se lisent pas comme du texte.
error-unsupported-version = La version { $version } n'est pas prise en charge ; version écrite : { $supported }.
error-desktop-not-running = Aucune application PlanCraft ouverte : lancez l'application de bureau, puis relancez « plancraft-cli mcp --connect ».
error-item-not-found = L'objet « { $item_id } » n'est pas dans la bibliothèque.
error-fixture-not-found = L'appareil sanitaire « { $fixture_id } » n'existe pas.
error-pipe-not-found = Le tronçon de réseau « { $pipe_id } » n'existe pas.
error-object-not-resizable = L'objet « { $item_id } » a une taille fixe.
error-panel-not-found = Le tableau électrique « { $panel_id } » n'existe pas.
error-circuit-not-found = Le circuit « { $circuit_id } » n'existe pas.
error-equipment-not-found = L'équipement « { $equipment_id } » (de tableau, de chauffage ou de ventilation) n'existe pas.
error-invalid-host = Ce support ne convient pas à cet équipement : { $type ->
    [radiator] { hvac-type-radiator }
    [underfloor_heating] { hvac-type-underfloor-heating }
    [heat_pump_indoor] { hvac-type-heat-pump-indoor }
    [heat_pump_outdoor] { hvac-type-heat-pump-outdoor }
    [boiler] { hvac-type-boiler }
    [water_tank] { hvac-type-water-tank }
    [ventilation_unit] { hvac-type-ventilation-unit }
    [extract_vent] { hvac-type-extract-vent }
    [air_inlet] { hvac-type-air-inlet }
   *[other] { $type }
} ({ $host ->
    [wall] sur un mur
    [floor] au sol
    [ceiling] au plafond
   *[other] { $host }
}).
error-cabinet-not-found = Le meuble de cuisine « { $cabinet_id } » n'existe pas.
error-run-too-short = Le linéaire de { $length } mm est trop court : aucun module (le plus étroit fait { $min } mm) ni fileur ne tombe juste.
error-model-too-complex = Le modèle compte { $triangles } triangles, plus que le maximum réglé ({ $max }).
error-invalid-model = Le modèle 3D est illisible : { $detail }.
error-item-in-use = L'objet « { $item_id } » est posé { $count } fois dans le projet.
error-block-name-taken = Un bloc « { $name } » existe déjà dans la bibliothèque.
error-block-not-found = Bloc introuvable : { $block_id }.
error-blocks-overlap = Des blocs se chevauchent : { $block_ids }.
error-invalid-block = Fichier de bloc invalide ({ $detail }).
error-roof-not-found = { $roof_id ->
    [none] Ce projet n'a pas de toiture.
   *[other] La toiture « { $roof_id } » n'existe pas.
}
error-no-exterior-walls = Le niveau « { $level_id } » n'a aucun mur extérieur pour porter une toiture.
error-invalid-slope = La pente d'un pan doit être supérieure à 0° et au plus de 75°.
error-edge-not-found = La toiture n'a pas de côté numéro { $edge_index }.
error-dormer-not-found = La lucarne « { $dormer_id } » n'existe pas.
error-dormer-out-of-plane = Cette lucarne sort de son pan de toiture ou passe par-dessus un creux : changez ses dimensions ou sa pente, ou placez-la ailleurs. Une terrasse rentrante doit rester à l'intérieur des murs extérieurs plus hauts que son sol.
error-dormer-panels-too-thick = Avec ces épaisseurs, il ne reste plus la place de la fenêtre dans la lucarne : réduisez-les, ou agrandissez la lucarne.
error-facade-wall-not-found = Aucun mur de façade ne longe l'égout sous la lucarne : posez-la au-dessus d'un mur extérieur.
error-bay-out-of-dormer = La baie est plus large ou plus haute que la place libre dans cette lucarne, entre ses parois.
error-opening-out-of-plane = Cette fenêtre de toit sort de son pan de toiture ou passe par-dessus un creux : changez ses dimensions ou placez-la ailleurs.
error-roof-opening-overlap = Une lucarne ou une fenêtre de toit occupe déjà cet endroit.
error-framing-not-found = La charpente « { $framing_id } » n'existe pas.
error-worktop-not-found = Le plan de travail « { $worktop_id } » n'existe pas.
error-cutout-not-found = La découpe « { $cutout_id } » n'existe pas.
error-cutout-outside-worktop = La découpe sort du plan de travail.
error-cutout-overlap = Il n'y a pas la place : une autre découpe du plan de travail est au même endroit.
error-worktop-required = Cliquez un plan de travail : la plaque et l'évier s'y posent.
error-unknown-locale = La locale « { $locale } » n'est pas disponible (langues : { $allowed }).
error-invalid-value = La valeur « { $value } » est illisible : nombre, date ISO 8601 (AAAA-MM-JJ) ou code de devise ISO 4217 attendu.
error-host-too-small = L'appareil de { $width } mm ne tient pas dans un meuble de { $host_width } mm.
error-host-unsuitable = Cet appareil n'entre pas dans ce meuble : un four va dans un meuble bas ou une colonne, un lave-vaisselle dans un meuble bas, un réfrigérateur dans une colonne ou contre un mur.
error-host-occupied = Ce meuble contient déjà un appareil.
error-appliance-not-found = L'appareil « { $appliance_id } » n'existe pas.
error-conflicting-infill = Le remplissage ne peut pas imposer à la fois un espacement et un nombre d'éléments.
error-railing-not-found = Le garde-corps « { $railing_id } » n'existe pas.
error-invalid-thickness = Épaisseur de mur impossible ({ $thickness } mm) : chaque extrémité doit garder une épaisseur positive, en pied comme en tête une fois les fruits retranchés.
error-invalid-format = Format de pose invalide : les dimensions de l'élément doivent être positives ({ $w } × { $h } mm) et le joint positif ou nul ({ $joint } mm).
error-layout-not-found = La pièce « { $room_id } » n'a pas de calepinage.
error-defect-not-found = Le désordre « { $defect_id } » n'existe pas.
error-unsupported-image = { $named ->
    [false] Ce fichier n'est pas une image reconnue (PNG, JPEG, WebP, TIFF), ou il est abîmé.
   *[other] Le fichier « { $path } » n'est pas une image reconnue (PNG, JPEG, WebP, TIFF), ou il est abîmé.
}
error-image-too-many-pixels = { $named ->
    [false] Cette image est trop grande
   *[other] L'image « { $path } » est trop grande
} : { $width } × { $height } pixels. Pour cette sorte d'image, PlanCraft admet { $max_megapixels } millions de pixels. { $grey ->
    [true] Réduisez ses dimensions, puis recommencez.
   *[other] Réduisez ses dimensions ou convertissez-la en niveaux de gris, puis recommencez.
}
error-paragraph-not-found = Le paragraphe « { $paragraph_id } » n'existe pas dans le descriptif.
error-revision-description-required = L'objet de la révision est vide : décrivez la modification.
error-revision-scheme-locked = La feuille « { $sheet_id } » a déjà des indices dans une autre suite.
error-zone-out-of-wall = La zone sort de la face du mur « { $wall_id } » (longueur { $length } mm, hauteur { $height } mm).
error-walls-not-contiguous = Le mur « { $wall_id } » ne touche pas le précédent : une zone ne continue que sur des murs contigus.
error-zone-not-found = La zone de revêtement « { $zone_id } » n'existe pas.
error-above-structural-ceiling = Le faux plafond ({ $height } mm, épaisseur { $thickness } mm, isolant compris) dépasse le plafond porteur ({ $structural } mm).
error-ceiling-not-found = Faux plafond « { $ceiling_id } » introuvable.
error-boxing-not-found = Coffrage « { $boxing_id } » introuvable.
error-invalid-path = Tracé invalide : au moins deux points, sans segment nul.
error-render-too-large = Rendu trop grand : { $width } × { $height } pixels demandés, { $max_width } × { $max_height } au plus.
error-unknown-trade = L'outil « { $tool } » de la commande « { $command } » déclare un métier inconnu : « { $trade } ».
error-unknown-icon = L'outil « { $tool } » de la commande « { $command } » déclare une icône absente du manifeste : « { $icon } ».
error-tool-duplicate = L'outil « { $id } » est déclaré deux fois (commande « { $command } »).
error-tool-not-found = Aucun outil « { $tool } » au registre.
error-tool-gesture-invalid = Le geste « { $gesture } » de l'outil « { $tool } » ne trouve pas ses champs dans la commande « { $command } ».
error-category-mismatch = Catégories différentes : « { $source } » ne peut pas être remplacé par « { $target } ».
error-no-roof-above = Aucun pan de toiture ne couvre le mur « { $wall_id } ».
error-split-out-of-range = Le point de coupe doit être à l'intérieur du mur ({ $length } mm de long), à au moins 1 mm de ses extrémités.
error-split-through-opening = Le point de coupe traverse l'ouverture ou la niche « { $opening_id } ».
error-walls-not-aligned = Les deux murs ne sont pas alignés (0,5° et 1 mm de tolérance).
error-walls-differ = Les deux murs n'ont pas les mêmes type, épaisseur, hauteur, catégorie, ou ne touchent pas la même chose de l'autre côté.
error-walls-not-touching = Les deux murs ne se touchent pas bout à bout.
error-no-intersection = Le prolongement du mur ne rencontre pas le tracé du mur cible.
error-walls-not-chained = Les murs ne forment pas une seule chaîne raccordée bout à bout.
error-element-not-found = L'élément « { $id } » n'existe pas dans ce document.
error-clipboard-empty = Le presse-papiers est vide : copiez d'abord des éléments.
error-array-too-large = Réseau de { $count } exemplaires refusé : { $max } au plus.
error-degenerate-axis = L'axe de symétrie doit passer par deux points distincts.
error-help-not-found = Aucune page d'aide pour « { $id } ».

error-issue-not-found = La remarque « { $issue_id } » n'existe pas.
error-viewpoint-not-found = Le point de vue « { $viewpoint_id } » n'existe pas dans cette remarque.
error-invalid-bcf = Fichier BCF illisible : { $detail }
error-bcf-too-large = Fichier BCF trop volumineux ou trop complexe pour être ouvert. Demandez un fichier avec moins de remarques, de captures ou d'objets liés.
error-tab-not-found = L'onglet « { $tab_id } » n'est pas ouvert.
error-tab-not-closable = L'onglet du plan ne se ferme pas.
error-invalid-sh3d = Fichier .sh3d illisible : { $detail }
error-unknown-method = La méthode « { $method } » n'existe pas dans le pack du projet (méthodes : { $allowed }).

# Codes déclarés sans message jusqu'au contrôle de complétude du registre (S26.5).
error-anchor-not-found = L'accroche de cote « { $field } » ne désigne aucun objet de la vue.
error-dimension-not-found = La cote « { $dimension_id } » n'existe pas.
error-dimension-empty = Rien à mesurer dans ce sens : la cote vaudrait zéro.
error-unsupported-view = La vue « { $view } » ne s'exporte pas au format { $format }.

# S25.10
error-recovery-in-use = Le projet « { $project_id } » est ouvert dans un autre programme, qui se sert de cette récupération. Fermez-le là-bas, puis réessayez.
error-recovery-not-found = Aucune récupération pour le projet « { $project_id } ».
error-recovery-unreadable = La récupération du projet ne peut pas être lue ; elle est gardée dans le dossier « { $folder } ».

# S25.9
error-format-unknown = Format de « { $name } » non reconnu : ce fichier ne peut être ni ouvert ni importé.
error-format-not-supported = « { $name } » est au format { $format_id }, que PlanCraft ne sait pas encore lire.

# S25.2
error-storage-failed = Les préférences ne peuvent pas être enregistrées dans « { $path } ».
error-nothing-to-freeze = Aucun prix à figer : aucun code utilisé n'a de prix dans votre bibliothèque.

# Assistant intégré (S14.13)
error-assistant-not-configured = Aucune IA n'est connectée : choisissez-en une dans le panneau Assistant, ou connectez un agent externe en MCP.
error-assistant-address-refused = Adresse refusée : elle doit commencer par https://. Le http:// n'est accepté que pour un service ouvert sur cet ordinateur (localhost).
error-assistant-failed = { $reason ->
    [auth] Le fournisseur de l'assistant refuse la clé : vérifiez-la dans le panneau Assistant. { $detail }
    [network] Le fournisseur de l'assistant ne répond pas : vérifiez la connexion à Internet, ou ouvrez le logiciel s'il est sur cet ordinateur. { $detail }
    [rate_limited] Le fournisseur de l'assistant est surchargé ou votre quota est atteint : réessayez plus tard. { $detail }
    [billing] Le compte chez le fournisseur de l'assistant n'a plus de crédit : ajoutez un moyen de paiement chez lui. { $detail }
    [model] Le modèle choisi est introuvable ou ne sait pas utiliser les outils de PlanCraft : choisissez-en un autre dans le panneau Assistant. { $detail }
    [context] La mémoire de travail du modèle est trop petite pour lire un projet : augmentez-la (64 000 conseillés) dans les réglages du logiciel. { $detail }
    [refused] L'assistant a refusé cette demande.
    [too_long] L'assistant n'a pas abouti : demandez une modification plus simple.
   *[provider] L'assistant n'a pas rendu de réponse utilisable. { $detail }
}
error-keychain-unavailable = Le trousseau du système est indisponible, la clé n'est pas enregistrée : { $detail }

# S12.12
error-invalid-ids = Le fichier IDS n'est pas conforme au schéma IDS 1.0 ({ $detail }).
error-invalid-ifc = Le fichier IFC est illisible à la ligne { $line } ({ $detail }).
error-structure-no-room = Aucune pièce fermée ne contient ce point.
error-rule-unverified = La règle « { $rule_id } » n'est pas vérifiée sur le texte officiel : impossible d'établir l'attestation.
error-lot-not-concerned = Le lot « { $lot_id } » n'est ni un logement ni un local professionnel : pas de surface privative.
error-texture-too-large = Image trop grande pour une texture : { $width } × { $height } px, { $size } octets (au plus 4096 px de côté et 16 Mio).
error-invalid-face = La face « { $face } » n'existe pas sur cet objet.

# Contrôle thermique (S19.4)
error-climate-zone-unknown = Zone climatique inconnue : renseignez le code postal du chantier, en France métropolitaine.
error-climate-zone-unknown-department = Zone climatique inconnue : la règle ne couvre pas le département { $department }, seulement la France métropolitaine.
error-climate-zone-unknown-country = Zone climatique inconnue : le chantier est dans le pays { $country }, la règle ne couvre que la France métropolitaine.

# Raccourcis clavier (S25.3)
error-action-not-found = L'action « { $action } » n'existe pas.
error-shortcut-conflict = Le raccourci { $shortcut } sert déjà à « { $name } ».
error-shortcut-reserved = Le raccourci { $shortcut } est réservé par le système ou par PlanCraft.
error-shortcut-invalid = « { $shortcut } » ne peut pas servir de raccourci ici. Un outil prend une lettre seule, Ctrl (Cmd sur Mac) avec une lettre, ou une touche de fonction. Un menu prend Ctrl ou Cmd avec une lettre, un chiffre ou un signe, ou une touche de fonction.
error-not-recognized = Trait non reconnu : tracez un trait plus long et plus droit.
error-survey-not-found = Ce relevé n'est plus en cours.
error-survey-not-closed = Le tour de la pièce ne se ferme pas : il reste { $gap_mm } mm d'écart. Reprenez la dernière mesure ou vérifiez les angles.
error-survey-crosses = Les murs relevés ne forment pas une pièce : vérifiez les angles et le sens du tour.
error-survey-closed = Le tour de la pièce est fermé : terminez le relevé, ou reprenez la dernière mesure.
error-survey-empty = Le relevé n'a pas encore de mesure.
